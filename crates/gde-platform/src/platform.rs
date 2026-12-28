//! Contrato da camada de sistema: o que o app precisa do sistema operacional, e nada mais.
//!
//! O app em Electron tem esse contrato espalhado em `electron/win32.cjs` (foco, teclas, área de
//! transferência) e no `globalShortcut` do Electron (atalhos). Aqui ele vira um trait, para o
//! Windows entrar pelo mesmo caminho sem mexer nas telas.
//!
//! Correspondência com o app em Electron, para o porte continuar mecânico:
//!
//! | App em Electron | Porte |
//! | --- | --- |
//! | `win32.cjs` → `matchGame`, `matchByExe` (a regra, sem sistema) | [`game_window`](crate::game_window) |
//! | `win32.cjs` → `foregroundInfo`, `gameWindowExists` | [`linux::focus`](crate::linux::focus) |
//! | `win32.cjs` → `sendAdvancedCopy`, `copyItemForPrice`, `sendChatPaste`, `sendKeyTap`, `sendCtrlTap` | [`linux::keyboard`](crate::linux::keyboard) |
//! | `globalShortcut` do Electron (`registerHotkeys` em `main.cjs`) | [`keys`](crate::keys) + [`linux::hotkeys`](crate::linux::hotkeys) |
//! | `clipboard` do Electron | [`clipboard`](crate::clipboard) |
//! | `electron/poe-paths.cjs` | [`poe_paths`](crate::poe_paths) |
//! | `electron/log-watcher.cjs` | [`log_watcher`](crate::log_watcher) |
//! | `src/app/core/log-watcher.service.ts` | [`log_state`](crate::log_state) |

use gde_core::overlay::{Point, Screen};
use gde_core::UiLang;

/// Contrato do ícone na bandeja.
///
/// Existe pelo mesmo motivo do [`Platform`]: a janela principal guarda o ícone **pelo contrato**,
/// não pela implementação, então `gde-ui` não precisa de um `#[cfg(target_os = …)]` por uso. No
/// Linux quem cumpre é [`crate::linux::tray::Tray`] (StatusNotifierItem); o Windows entra por
/// aqui. Onde não houver bandeja, não há implementação nenhuma e o app roda sem ícone.
pub trait TrayIcon: Send {
    /// Troca o idioma do menu (Configurações → Idioma).
    fn set_lang(&self, lang: UiLang);

    /// A versão nova que o atualizador achou, ou `None` quando não há mais: o ícone ganha (ou perde) o ponto, a dica
    /// passa a dizer a versão e o menu ganha o item que abre o Guia com o aviso.
    fn set_update(&self, update: Option<TrayUpdate>);
}

/// A versão nova, como o ícone da bandeja precisa dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayUpdate {
    pub version: String,
    /// A cor do ponto no canto do ícone (vermelho, verde, azul). Vem do tema da interface: esta camada não tem cores.
    pub dot: [u8; 3],
}

/// O que o jogador pediu pelo ícone da bandeja, igual nos dois sistemas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayRequest {
    /// Clique no ícone: mostra se está escondida, esconde se está à vista.
    Toggle,
    /// "Abrir o Guia".
    Show,
    /// "Atualizar para a X": abre o Guia com o aviso da versão nova à vista. Quem decide instalar é o jogador, lá.
    Update,
    /// "Sair" — fecha o app de verdade (fechar no X só esconde).
    Quit,
}

/// Qual regra reconheceu a janela do jogo — o campo `via` do app em Electron.
///
/// Vai para o `debug.log` com o mesmo rótulo de hoje, para os relatos de problema continuarem
/// comparáveis entre as duas versões. Não é texto de interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Strategy {
    /// Nenhuma regra reconheceu: a janela em foco não é o jogo.
    #[default]
    None,
    /// Classe e título combinam (no Linux: `steam_app_2694490` + `Path of Exile 2`; no Windows: `POEWindowClass` e um
    /// título com `Path of Exile 2`).
    ClassAndTitle,
    /// Classe do Steam com título diferente do esperado (cliente traduzido, título vazio).
    SteamClass,
    /// Texto que o jogador escolheu nas Configurações (`window.gameTitle`).
    PlayerTitle,
    /// Só o título: outro cliente, streaming, janela sem classe conhecida.
    TitleOnly,
    /// Só a classe, com título traduzido ou vazio: `POEWindowClass` no Windows, o cliente da GGG sob Wine no Linux.
    ClassOnly,
    /// Último recurso: o nome do processo dono da janela.
    Executable,
}

impl Strategy {
    /// Rótulo do `debug.log`, igual ao do app em Electron.
    pub fn log_label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::ClassAndTitle => "classe+título",
            Self::SteamClass => "classe do Steam",
            Self::PlayerTitle => "título do jogador",
            Self::TitleOnly => "só título",
            Self::ClassOnly => "só classe",
            Self::Executable => "executável",
        }
    }

    /// Reconheceu o jogo?
    pub fn matched(self) -> bool {
        self != Self::None
    }
}

/// Qual camada do sistema respondeu quem está em foco. O Linux tenta na ordem medida na prova de
/// conceito: XWayland primeiro, porque é o que o jogo usa sob Proton.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusSource {
    /// Ninguém respondeu: o app segue sem detecção de foco (como o Windows sem o `user32`).
    #[default]
    None,
    /// `x11rb` lendo `_NET_ACTIVE_WINDOW` do XWayland.
    X11,
    /// `zwlr_foreign_toplevel_manager_v1` (sway, Hyprland). Tem estado de foco.
    WlrToplevel,
    /// `ext_foreign_toplevel_list_v1` (COSMIC). **Lista** janelas, não diz qual está em foco.
    ExtToplevelList,
    /// `GetForegroundWindow` do Windows.
    Win32,
}

impl FocusSource {
    pub fn log_label(self) -> &'static str {
        match self {
            Self::None => "nenhuma",
            Self::X11 => "x11",
            Self::WlrToplevel => "wlr-toplevel",
            Self::ExtToplevelList => "ext-toplevel-list",
            Self::Win32 => "win32",
        }
    }
}

/// Quem está em primeiro plano. Porte do `foregroundInfo()` do `win32.cjs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreground {
    /// Deu para consultar o sistema. `false` = o app não sabe, e aí **assume o jogo em foco**,
    /// como o app em Electron faz quando o `user32` não carrega: melhor agir do que travar tudo.
    pub available: bool,
    pub poe_focused: bool,
    pub via: Strategy,
    pub source: FocusSource,
    pub title: String,
    pub class: String,
    /// A janela da frente é do próprio Guia (a principal ou um overlay, como o menu de macros com o teclado). No Linux
    /// fica `false`: as janelas do Guia são do Wayland, e a consulta pelo X11 não as vê (a classe vem vazia).
    pub ours: bool,
}

impl Default for Foreground {
    fn default() -> Self {
        Self {
            available: false,
            poe_focused: true,
            via: Strategy::None,
            source: FocusSource::None,
            title: String::new(),
            class: String::new(),
            ours: false,
        }
    }
}

impl Foreground {
    /// Consulta que funcionou e disse "não é o jogo".
    pub fn other_window(source: FocusSource, class: String, title: String) -> Self {
        Self { available: true, poe_focused: false, via: Strategy::None, source, class, title, ours: false }
    }

    /// Outra janela está na frente: não é o jogo, nem uma janela do Guia, nem uma que a consulta não sabe dizer qual é
    /// (no Linux, as do Wayland, entre elas as do Guia). É quando o menu aberto por cima do jogo tem de fechar.
    pub fn someone_else(&self) -> bool {
        !self.poe_focused && !self.ours && !self.class.is_empty()
    }
}

/// Onde o jogo está na área de trabalho. É o que os overlays precisam para nascer no monitor certo e
/// no tamanho certo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamePlace {
    /// O nome do monitor, como o sistema o chama (`DP-1`). Vazio quando não dá para saber.
    pub monitor: String,
    /// O retângulo do monitor, em pixels da área de trabalho.
    pub screen: Screen,
    /// O clique **não chega** aos overlays por cima do jogo, e eles mandam usar as teclas. Cada sistema diz quando: no
    /// Linux, com o jogo cobrindo o monitor, o Wine prende o ponteiro (medido em 30/11/2026); no Windows o clique chega
    /// mesmo assim (medido em 06/12/2026, com o PoE2 em janela sem bordas do tamanho do monitor).
    pub clicks_blocked: bool,
}

/// Quantas cópias já houve nesta sessão. Só conta: o que foi copiado não vem junto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Copies {
    /// Todas. Serve para saber que o texto que o app pôs já chegou ao lado do jogo.
    pub all: u64,
    /// As que podem ser do jogo. No Linux, as feitas do lado X11, que é onde ele está: o que um programa do
    /// Wayland copia (navegador, gerenciador de senhas) chega lá pelas mãos do compositor, e não entra aqui.
    pub game_side: u64,
}

/// Como o app recebe os atalhos globais.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HotkeyMode {
    /// Lendo `/dev/input` com evdev. Único caminho que funciona no Wayland hoje (o portal
    /// `GlobalShortcuts` não existe no COSMIC) e vem com as regras de privacidade do evdev.
    #[default]
    Evdev,
    /// O jogador registra o atalho no próprio compositor, que chama `guia-do-exilado --acao <id>`.
    /// O app **não** lê o teclado neste modo.
    Compositor,
    /// Windows: o Guia registra cada combinação no sistema (`RegisterHotKey`, como o `globalShortcut` da 0.6.0), só com o
    /// jogo em foco. O Windows avisa o aperto; o Guia não lê o teclado.
    Registered,
}

/// Um atalho que o app quer ouvir. O `id` é o nome do campo em `config.hotkeys`
/// (`omnikey`, `hideout`, `macroMenu`…), para o porte não inventar nomes novos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub id: String,
    /// Como está no `config.json`: `"Ctrl+Alt+D"`, `"F6"`, `"Capslock"`.
    pub accel: String,
    /// Só vale com o PoE 2 em foco. Vem ligado: é a regra do evdev, e desligar é exceção
    /// (o Guia tem ações que valem com a janela dele na frente).
    pub only_with_game: bool,
    /// Também avisar quando o jogador soltar a tecla (o ESC de hoje precisa saber se foi toque
    /// rápido ou segurada). Sem isso, nem a soltura é olhada.
    pub watch_release: bool,
}

impl Binding {
    /// Atalho que só age dentro do jogo — o caso comum.
    pub fn in_game(id: &str, accel: &str) -> Self {
        Self { id: id.into(), accel: accel.into(), only_with_game: true, watch_release: false }
    }

    /// Atalho que vale mesmo fora do jogo (ex.: mostrar/esconder o HUD).
    pub fn anywhere(id: &str, accel: &str) -> Self {
        Self { id: id.into(), accel: accel.into(), only_with_game: false, watch_release: false }
    }

    pub fn watching_release(mut self) -> Self {
        self.watch_release = true;
        self
    }
}

/// Por que um atalho não entrou. Vira o aviso de "atalho em conflito" das Configurações —
/// o `hotkeyConflicts` de hoje, agora com o motivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// Campo vazio: o jogador não escolheu tecla (não é erro).
    Empty,
    /// Texto que o app não sabe ler ("Ctrl+" ou uma tecla fora da lista).
    Unsupported,
    /// Dois atalhos na mesma combinação: só o primeiro vale, como hoje.
    Duplicate,
    /// Nenhum teclado legível tem essa tecla.
    NoDevice,
    /// Sem permissão em `/dev/input` (o jogador não está no grupo `input`).
    NoAccess,
    /// O app está no modo em que o compositor cuida dos atalhos.
    CompositorMode,
    /// Outro programa já registrou a combinação no Windows (overlay da placa de vídeo, Discord, gravador...).
    Taken,
}

impl RejectReason {
    /// Chave do dicionário, para as Configurações explicarem o motivo nos dois idiomas.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Empty => "hotkey.reject.empty",
            Self::Unsupported => "hotkey.reject.unsupported",
            Self::Duplicate => "hotkey.reject.duplicate",
            Self::NoDevice => "hotkey.reject.nodevice",
            Self::NoAccess => "hotkey.reject.noaccess",
            Self::CompositorMode => "hotkey.reject.compositor",
            Self::Taken => "hotkey.reject.taken",
        }
    }
}

/// Atalho recusado, com o motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub id: String,
    pub accel: String,
    pub reason: RejectReason,
}

/// O que valeu e o que não valeu ao registrar os atalhos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HotkeyReport {
    pub mode: HotkeyMode,
    /// `id` dos atalhos que estão no ar.
    pub accepted: Vec<String>,
    pub rejected: Vec<Rejected>,
}

impl HotkeyReport {
    /// Combinações recusadas, como o `hotkeyConflicts` de hoje espera (sem as vazias, que não
    /// são conflito).
    pub fn conflicts(&self) -> Vec<&str> {
        self.rejected
            .iter()
            .filter(|r| r.reason != RejectReason::Empty)
            .map(|r| r.accel.as_str())
            .collect()
    }
}

/// Aperto ou soltura de um atalho configurado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Press,
    Release,
}

/// Um atalho do jogador chegou. **Uma tecla do jogador = uma ação.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyFired {
    pub id: String,
    pub phase: Phase,
}

/// Uma tecla do menu de macros ou de regex que chega como atalho ([`Platform::set_menu_keys`]), com o `id` de
/// [`MenuKey::id`] no [`HotkeyFired`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    /// 1 a 9, da fileira de cima ou do teclado numérico.
    Digit(u8),
    Up,
    Down,
    Enter,
    Escape,
}

impl MenuKey {
    const PREFIX: &'static str = "menu.";

    /// O nome que vai no [`HotkeyFired`]. Nenhum atalho das Configurações começa assim.
    pub fn id(self) -> String {
        let name = match self {
            Self::Digit(digit) => return format!("{}{digit}", Self::PREFIX),
            Self::Up => "up",
            Self::Down => "down",
            Self::Enter => "enter",
            Self::Escape => "esc",
        };
        format!("{}{name}", Self::PREFIX)
    }

    /// A tecla de um [`HotkeyFired`], se ele for de uma.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.strip_prefix(Self::PREFIX)? {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "enter" => Some(Self::Enter),
            "esc" => Some(Self::Escape),
            digit => digit.parse().ok().filter(|digit| (1..=9).contains(digit)).map(Self::Digit),
        }
    }
}

/// Uma tecla do campo de número da janela de preço que chega como atalho ([`Platform::set_typing_keys`]), com o `id`
/// de [`TypingKey::id`] no [`HotkeyFired`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypingKey {
    /// 0 a 9, da fileira de cima ou do teclado numérico.
    Digit(u8),
    /// A vírgula ou o ponto (os dois valem como separador decimal).
    Decimal,
    Minus,
    Backspace,
    Enter,
    Escape,
}

impl TypingKey {
    const PREFIX: &'static str = "type.";

    /// O nome que vai no [`HotkeyFired`]. Nenhum atalho das Configurações começa assim.
    pub fn id(self) -> String {
        let name = match self {
            Self::Digit(digit) => return format!("{}{digit}", Self::PREFIX),
            Self::Decimal => "dec",
            Self::Minus => "minus",
            Self::Backspace => "back",
            Self::Enter => "enter",
            Self::Escape => "esc",
        };
        format!("{}{name}", Self::PREFIX)
    }

    /// A tecla de um [`HotkeyFired`], se ele for de uma.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.strip_prefix(Self::PREFIX)? {
            "dec" => Some(Self::Decimal),
            "minus" => Some(Self::Minus),
            "back" => Some(Self::Backspace),
            "enter" => Some(Self::Enter),
            "esc" => Some(Self::Escape),
            digit if digit.len() == 1 => digit.parse().ok().filter(|digit| *digit <= 9).map(Self::Digit),
            _ => None,
        }
    }
}

/// A lista de atalhos que o app registra, montada da config — porte do `registerHotkeys()` do
/// `main.cjs`, inclusive quais atalhos só valem dentro do jogo.
///
/// Os `id` são os nomes dos campos em `config.hotkeys` (mais `escMenu`, que no app em Electron é um
/// `Escape` fixo). Quem **age** sobre cada um é o app; esta camada só entrega.
pub fn bindings_from_config(config: &gde_core::AppConfig) -> Vec<Binding> {
    let hk = &config.hotkeys;
    let mut lista = Vec::new();

    // Macro de chat e menus: o app em Electron confere o foco dentro do próprio tratador.
    lista.push(Binding::in_game("hideout", &hk.hideout));
    if config.window.esc_menu {
        // O ESC precisa das duas pontas: toque rápido devolve a tecla ao jogo, segurar abre o Guia.
        lista.push(Binding::in_game("escMenu", "Escape").watching_release());
    }
    lista.push(Binding::in_game("macroMenu", &hk.macro_menu));
    lista.push(Binding::in_game("regexMenu", &hk.regex_menu));

    if config.price.enabled {
        lista.push(Binding::in_game("priceLocked", &hk.price_locked));
        lista.push(Binding::in_game("priceCheck", &hk.price_check));
    }
    // O card do PoB2 (nasce sem tecla: vazio não entra).
    lista.push(Binding::in_game("pobCompare", &hk.pob_compare));
    // O card da "Minha build" (Alt+B): só com a função ligada e uma build seguida.
    if gde_core::hotkeys::active(config, "followBuild") {
        lista.push(Binding::in_game("followBuild", &hk.follow_build));
    }

    // Andar no guia e pausar o cronômetro valem com a janela do Guia na frente também.
    lista.push(Binding::anywhere("prev", &hk.prev));
    lista.push(Binding::anywhere("next", &hk.next));
    lista.push(Binding::anywhere("pause", &hk.pause));
    lista.push(Binding::anywhere("toggleHud", &hk.toggle_hud));

    if config.item_info.omnikey {
        lista.push(Binding::in_game("omnikey", &hk.omnikey));
    }

    // Campo vazio não é atalho: sai daqui para não virar "recusado" sem motivo.
    lista.retain(|binding| !binding.accel.trim().is_empty());
    lista
}

/// O que o app precisa do sistema. Object-safe de propósito: a interface guarda um
/// `Box<dyn Platform>` e não sabe em qual sistema está rodando.
pub trait Platform: Send {
    /// Nome da implementação, para o `debug.log` ("linux", "windows").
    fn name(&self) -> &'static str;

    /// Quem está em primeiro plano agora, e por qual regra o jogo foi reconhecido.
    fn foreground(&mut self) -> Foreground;

    /// Existe janela do jogo aberta (mesmo sem foco)? `None` = não deu para consultar.
    /// Serve ao aviso "jogo não encontrado".
    fn game_window_exists(&mut self) -> Option<bool>;

    /// Em que monitor o jogo está. Sem o jogo aberto, responde com o monitor principal. `None` = não
    /// deu para consultar.
    fn game_place(&mut self) -> Option<GamePlace>;

    /// Onde o mouse está, em pixels da área de trabalho. `None` = não deu para saber.
    ///
    /// No Linux só vale com o mouse em cima do jogo (ou de outra janela X11): fora, é a última posição
    /// vista. Serve para abrir um overlay ao lado dele e para notar que ele se afastou.
    fn cursor(&mut self) -> Option<Point>;

    /// Quantas cópias já houve, **sem ler nenhuma** — o `GetClipboardSequenceNumber` do Windows. `None` =
    /// esta máquina não sabe dizer.
    ///
    /// É o que deixa o app ler a área de transferência só quando o jogador acabou de copiar algo dentro do
    /// jogo: o que ele copiou antes, no navegador ou no gerenciador de senhas, nunca é lido.
    fn copies(&mut self) -> Option<Copies>;

    /// Texto extra que conta como o jogo (`window.gameTitle` das Configurações).
    fn set_extra_title(&mut self, title: &str);

    /// Registra os atalhos. Chamada de novo a cada mudança nas Configurações, como hoje.
    fn set_hotkeys(&mut self, bindings: &[Binding]) -> HotkeyReport;

    /// O menu de macros ou de regex está à vista (chamada a cada volta; só muda algo quando o valor muda).
    ///
    /// No Windows o menu não pega o teclado: trazê-lo para a frente pediria uma tecla falsa mandada ao jogo, e o jogo
    /// perderia o foco. Enquanto ele está à vista, as teclas dele (1 a 9, as setas, o Enter e o Esc) viram atalhos e
    /// chegam como [`MenuKey`], e com ele fechado voltam a ser do jogo. Nos outros sistemas o menu pega o teclado
    /// sozinho, e isto não faz nada.
    fn set_menu_keys(&mut self, on: bool) {
        let _ = on;
    }

    /// As teclas do menu acompanham o foco sozinhas ([`Platform::set_menu_keys`])? No Windows sim: elas só ficam
    /// registradas com o jogo ou uma janela do Guia na frente, e com outro programa na frente já são dele. Ali o menu
    /// continua à vista (decisão do mantenedor, 06/12/2026). Nos outros sistemas o menu pega o teclado, e outro
    /// programa na frente o deixa sem ele: o menu fecha, porque à vista sem o teclado as teclas dele iriam ao jogo na
    /// volta.
    fn menu_keys_follow_focus(&self) -> bool {
        false
    }

    /// O jogador está digitando um número na janela de preço (chamada a cada volta; só muda algo quando o valor muda).
    ///
    /// No Windows a janela de preço não pega o teclado, pelo mesmo motivo do menu ([`Platform::set_menu_keys`]):
    /// enquanto o campo está aberto, as teclas dele (0 a 9, a vírgula e o ponto, o menos, o Backspace, o Enter e o Esc)
    /// viram atalhos e chegam como [`TypingKey`], e com ele fechado voltam a ser do jogo. No Linux a própria janela
    /// pega o teclado enquanto o campo está aberto, e isto não faz nada.
    fn set_typing_keys(&mut self, on: bool) {
        let _ = on;
    }

    /// Copia o item sob o cursor (`Ctrl+Alt+C`): a omnikey. Só com o jogo em foco.
    fn copy_item(&mut self) -> bool;

    /// Copia o item para a checagem de preço, soltando antes as teclas do atalho que o jogador
    /// usou. `keep` mantém os modificadores que ele continua segurando.
    fn copy_item_for_price(&mut self, accel: &str, keep: bool) -> bool;

    /// O jogador segura agora algum modificador deste atalho (Ctrl, Alt, Shift, Super)? É o que mantém a
    /// janela de preço aberta no modo que fecha sozinho, como no app em Electron (`holdMods`). Só o estado dos
    /// modificadores, nunca uma tecla, e nada é guardado. `false` = não segura, ou não dá para saber.
    fn holding(&mut self, accel: &str) -> bool {
        let _ = accel;
        false
    }

    /// Abre o chat, cola o comando e envia (`Enter`, `Ctrl+V`, `Enter`).
    fn chat_paste(&mut self) -> bool;

    /// Foca o campo de busca do vendedor e cola nele (`Ctrl+F`, `Ctrl+V`).
    fn search_paste(&mut self) -> bool;

    /// Lê a área de transferência. **Só responde com o jogo em foco** (ou quando não há detecção
    /// de foco nesta máquina): é o que amarra a leitura a uma ação do jogador dentro do jogo.
    fn clipboard_text(&mut self) -> Option<String>;

    /// Põe texto na área de transferência (o comando de chat antes do `Ctrl+V`).
    fn set_clipboard_text(&mut self, text: &str) -> bool;

    /// Segundos sem atividade do jogador, para o cronômetro pausar por inatividade. `None` quando
    /// esta máquina não sabe dizer — e aí o cronômetro não pausa, que é o lado seguro.
    fn idle_seconds(&mut self) -> Option<f64>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_janela_de_outro_programa_e_de_outro() {
        let outra = Foreground::other_window(FocusSource::Win32, "Chrome_WidgetWin_1".into(), "Navegador".into());
        assert!(outra.someone_else());
        assert!(!Foreground { ours: true, ..outra.clone() }.someone_else(), "a janela do Guia");
        assert!(!Foreground::other_window(FocusSource::X11, String::new(), String::new()).someone_else(), "sem classe");
        assert!(!Foreground { poe_focused: true, ..outra }.someone_else(), "o jogo");
    }

    #[test]
    fn a_tecla_do_menu_vai_e_volta_pelo_nome() {
        let todas = (1..=9).map(MenuKey::Digit).chain([MenuKey::Up, MenuKey::Down, MenuKey::Enter, MenuKey::Escape]);
        for tecla in todas {
            assert_eq!(MenuKey::from_id(&tecla.id()), Some(tecla), "{}", tecla.id());
        }
        for nome in ["menu.0", "menu.10", "menu.", "menu.x", "macro1", "escMenu", "omnikey"] {
            assert_eq!(MenuKey::from_id(nome), None, "{nome}");
        }
    }

    #[test]
    fn a_tecla_da_digitacao_vai_e_volta_pelo_nome() {
        let todas = (0..=9).map(TypingKey::Digit).chain([
            TypingKey::Decimal,
            TypingKey::Minus,
            TypingKey::Backspace,
            TypingKey::Enter,
            TypingKey::Escape,
        ]);
        for tecla in todas {
            assert_eq!(TypingKey::from_id(&tecla.id()), Some(tecla), "{}", tecla.id());
        }
        for nome in ["type.10", "type.", "type.x", "type.-1", "menu.1", "escMenu", "priceLocked"] {
            assert_eq!(TypingKey::from_id(nome), None, "{nome}");
        }
        assert_eq!(MenuKey::from_id(&TypingKey::Enter.id()), None, "as duas listas não se confundem");
    }

    #[test]
    fn sem_deteccao_de_foco_o_app_assume_o_jogo_em_foco() {
        // É o que o app em Electron faz quando o user32 não carrega: `{available:false, poeFocused:true}`.
        let f = Foreground::default();
        assert!(!f.available);
        assert!(f.poe_focused);
        assert!(!f.via.matched());
    }

    #[test]
    fn os_rotulos_do_via_sao_os_mesmos_do_app_atual() {
        assert_eq!(Strategy::ClassAndTitle.log_label(), "classe+título");
        assert_eq!(Strategy::PlayerTitle.log_label(), "título do jogador");
        assert_eq!(Strategy::TitleOnly.log_label(), "só título");
        assert_eq!(Strategy::ClassOnly.log_label(), "só classe");
        assert_eq!(Strategy::Executable.log_label(), "executável");
        assert_eq!(Strategy::None.log_label(), "");
    }

    #[test]
    fn a_lista_de_atalhos_sai_da_config_como_no_app_atual() {
        let mut config = gde_core::AppConfig::default();
        let lista = bindings_from_config(&config);
        let ids: Vec<&str> = lista.iter().map(|b| b.id.as_str()).collect();
        // Os padrões de hoje: omnikey, hideout, macroMenu, regexMenu e os dois de preço, mais o ESC.
        assert_eq!(
            ids,
            vec![
                "hideout", "escMenu", "macroMenu", "regexMenu", "priceLocked", "priceCheck",
                "omnikey"
            ],
            "prev/next/pause/toggleHud vêm vazios de fábrica e não entram"
        );
        let omnikey = lista.iter().find(|b| b.id == "omnikey").unwrap();
        assert_eq!(omnikey.accel, "Capslock");
        assert!(omnikey.only_with_game, "a regra do evdev");
        assert!(lista.iter().find(|b| b.id == "escMenu").unwrap().watch_release);

        // Desligar a omnikey e a checagem de preço tira os atalhos, como nas Configurações.
        config.item_info.omnikey = false;
        config.price.enabled = false;
        let lista = bindings_from_config(&config);
        assert!(lista.iter().all(|b| b.id != "omnikey" && b.id != "priceCheck"));

        // Atalho escolhido pelo jogador entra como "vale em qualquer lugar".
        config.hotkeys.toggle_hud = "F8".into();
        let lista = bindings_from_config(&config);
        let hud = lista.iter().find(|b| b.id == "toggleHud").unwrap();
        assert!(!hud.only_with_game);
    }

    #[test]
    fn conflito_nao_inclui_atalho_vazio() {
        let report = HotkeyReport {
            mode: HotkeyMode::Evdev,
            accepted: vec!["omnikey".into()],
            rejected: vec![
                Rejected { id: "prev".into(), accel: String::new(), reason: RejectReason::Empty },
                Rejected { id: "next".into(), accel: "Ctrl+Q".into(), reason: RejectReason::NoDevice },
            ],
        };
        assert_eq!(report.conflicts(), vec!["Ctrl+Q"]);
    }
}
