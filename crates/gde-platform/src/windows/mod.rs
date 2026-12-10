//! A camada do Windows: o trait [`Platform`] pelo crate `gde-win32`, o único do workspace com `unsafe`.
//!
//! Cada parte mora no seu arquivo, como no Linux. É o porte do `electron/win32.cjs` e do `globalShortcut` da 0.6.0:
//!
//! | Pergunta | Como |
//! | --- | --- |
//! | Quem está em foco? | `GetForegroundWindow` (classe, título e, só quando eles não bastam, o executável) |
//! | Existe janela do jogo? | `FindWindowW("POEWindowClass")`, depois a regra inteira nas janelas visíveis |
//! | Enviar tecla | `SendInput`, com o código virtual e o scancode |
//! | Onde o jogo está? | o monitor da janela do jogo (`MonitorFromWindow`) |
//! | Onde o mouse está? | `GetCursorPos` |
//! | Copiaram algo? | `GetClipboardSequenceNumber` (conta sem ler) e o processo dono da cópia |
//! | Receber atalho | `RegisterHotKey`, só com o jogo em foco |
//! | As teclas do menu de macros e de regex | `RegisterHotKey` também, só com o menu à vista: o menu não pega o teclado |
//!
//! Este módulo também é o [`crate::os`] do Windows: as funções que todo sistema oferece com os mesmos nomes.

pub mod access;
pub mod environment;
pub mod focus;
pub mod hotkeys;
pub mod keyboard;
pub mod programs;
pub mod setup;
pub mod tray;

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use gde_core::overlay::Point;

use crate::clipboard::Clipboard;
use crate::game_window::{GameMatcher, Host};
use crate::keys::Chord;
use crate::log::DebugLog;
use crate::platform::{Binding, Copies, Foreground, GamePlace, HotkeyFired, HotkeyReport, Platform, Strategy};
use crate::vk;

use gde_win32::window::WindowInfo;

use focus::Win32Focus;
use hotkeys::{Focus, Listener};
use keyboard::Keyboard;

/// Antes de qualquer thread e de a placa de vídeo ser aberta: o wgpu só pelo DirectX 12, sem o OpenGL, que travava o Guia
/// na troca do idioma do teclado, e sem o Vulkan, que deixava o driver dele na memória depois de a janela fechar
/// ([`environment::ensure`]).
pub fn prepare_process() {
    environment::ensure();
}

/// O Windows deixa um app trazer a própria janela para a frente.
pub fn can_raise_windows() -> bool {
    true
}

/// O idioma da interface do Windows (o primeiro da lista do jogador, `pt-BR`, `en-US`), para a 1ª abertura. É o que o
/// `app.getLocale()` do Electron devolvia na 0.6.0.
pub fn ui_language() -> Option<String> {
    sys_locale::get_locale()
}

/// Onde a Steam guarda a pasta dela no registro do usuário (`HKEY_CURRENT_USER`, valor `SteamPath`).
const STEAM_KEY: &str = r"Software\Valve\Steam";

/// As pastas onde o jogo pode estar, a busca da 0.6.0 ([`crate::poe_paths::windows_game_folders`]): as unidades locais e
/// as pastas da Steam (a do registro do usuário na frente das padrão). A pasta pessoal não entra: no Windows, nada do
/// jogo fica nela.
pub fn game_folders(_home: &std::path::Path) -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let unidades: Vec<PathBuf> = gde_win32::system::local_drives().into_iter().map(PathBuf::from).collect();
    let mut steam: Vec<PathBuf> =
        gde_win32::system::user_registry_text(STEAM_KEY, "SteamPath").map(PathBuf::from).into_iter().collect();
    steam.extend(crate::poe_paths::WINDOWS_STEAM_DEFAULTS.iter().map(PathBuf::from));
    crate::poe_paths::windows_game_folders(&unidades, &steam)
}

pub struct WindowsPlatform {
    matcher: GameMatcher,
    focus: Win32Focus,
    keyboard: Option<Keyboard>,
    hotkeys: Listener,
    clipboard: Clipboard,
    log: DebugLog,
    /// Último foco visto, para registrar só quando muda (como o app em Electron faz).
    ultimo: Foreground,
    /// O processo do jogo cuja elevação já foi conferida.
    elevacao_vista: u32,
    /// A última procura da janela do jogo, e quando. O pulso pergunta se ela existe e onde ela está, uma pergunta logo
    /// depois da outra, e cada uma percorria todas as janelas visíveis com o jogo fechado (até 10/12/2026).
    janela_vista: Option<(Instant, Option<WindowInfo>)>,
}

/// Quanto tempo a procura da janela do jogo vale: o bastante para as duas perguntas da mesma volta do pulso, pouco
/// demais para o jogo abrir ou fechar no meio.
const JANELA_VALE: Duration = Duration::from_millis(100);

impl WindowsPlatform {
    /// Monta a camada e devolve por onde os atalhos chegam. Nada aqui derruba o app: cada peça que faltar vira uma linha
    /// no `debug.log` e uma função que recusa.
    pub fn start(log: DebugLog) -> (Self, Receiver<HotkeyFired>) {
        let keyboard = match Keyboard::start(log.clone()) {
            Ok(teclado) => Some(teclado),
            Err(err) => {
                log.line(&format!("sem envio de tecla ({err})"));
                None
            }
        };
        Self::assemble(log, keyboard)
    }

    /// A camada, com o teclado que vier (os testes não criam nenhum).
    fn assemble(log: DebugLog, keyboard: Option<Keyboard>) -> (Self, Receiver<HotkeyFired>) {
        let (hotkeys, atalhos) = Listener::start(log.clone());
        let plataforma = Self {
            matcher: GameMatcher::new(Host::Windows),
            focus: Win32Focus::new(),
            keyboard,
            hotkeys,
            clipboard: Clipboard::new(log.clone()),
            log,
            ultimo: Foreground::default(),
            elevacao_vista: 0,
            janela_vista: None,
        };
        (plataforma, atalhos)
    }

    /// Só envia tecla com o jogo em foco: uma tecla do jogador, dentro do jogo, vira uma tecla nossa.
    fn com_o_jogo_em_foco(&mut self, acao: &str) -> bool {
        if self.foreground().poe_focused {
            return true;
        }
        self.log.line(&format!("{acao} recusado: o PoE 2 não está em foco"));
        false
    }

    fn teclado(&self, acao: &str) -> Option<&Keyboard> {
        match &self.keyboard {
            Some(teclado) => Some(teclado),
            None => {
                self.log.line(&format!("{acao} recusado: sem envio de tecla"));
                None
            }
        }
    }

    /// A janela do jogo, aberta mesmo sem foco ([`Win32Focus::game_window`]), procurada no máximo uma vez a cada
    /// [`JANELA_VALE`].
    fn janela_do_jogo(&mut self) -> Option<WindowInfo> {
        if let Some((quando, janela)) = &self.janela_vista {
            if quando.elapsed() < JANELA_VALE {
                return janela.clone();
            }
        }
        let janela = self.focus.game_window(&self.matcher);
        self.janela_vista = Some((Instant::now(), janela.clone()));
        janela
    }

    /// O jogo como administrador e o Guia não: o Windows recusaria o ESC devolvido, então ele não é registrado. Uma
    /// conferência por processo do jogo.
    fn conferir_elevacao(&mut self, pid: u32) {
        if pid == 0 || pid == self.elevacao_vista {
            return;
        }
        self.elevacao_vista = pid;
        let acima = access::game_above_us(gde_win32::process::elevation(pid), gde_win32::process::self_elevated());
        self.hotkeys.set_escape_blocked(acima);
    }
}

impl Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn foreground(&mut self) -> Foreground {
        let visto = self.focus.foreground(&self.matcher);
        let foco = visto.foreground;
        if foco.poe_focused != self.ultimo.poe_focused || foco.via != self.ultimo.via {
            // Mesma linha do app em Electron, para os relatos continuarem comparáveis.
            self.log.line(&format!(
                "foco: jogo={} via={} classe={} fonte={}",
                foco.poe_focused,
                foco.via.log_label(),
                if foco.class.is_empty() { "(nenhuma)" } else { &foco.class },
                foco.source.log_label()
            ));
            if foco.via.matched() && foco.via != Strategy::ClassAndTitle {
                self.log.line(&format!(
                    "jogo reconhecido por estratégia alternativa: via={} titulo={}",
                    foco.via.log_label(),
                    foco.title
                ));
            }
            self.ultimo = foco.clone();
        }
        if foco.poe_focused {
            self.conferir_elevacao(visto.pid);
        }
        // O registro dos atalhos acompanha o foco: é a outra metade da regra "só com o jogo em foco".
        self.hotkeys.set_focus(Focus { game: foco.poe_focused, ours: foco.ours, window: visto.window });
        foco
    }

    fn game_window_exists(&mut self) -> Option<bool> {
        Some(self.janela_do_jogo().is_some())
    }

    fn game_place(&mut self) -> Option<GamePlace> {
        let janela = self.janela_do_jogo();
        Win32Focus::place_of(janela.as_ref())
    }

    fn cursor(&mut self) -> Option<Point> {
        Win32Focus::cursor()
    }

    fn copies(&mut self) -> Option<Copies> {
        Some(self.focus.copies())
    }

    fn set_extra_title(&mut self, title: &str) {
        self.matcher.set_extra_title(title);
    }

    fn set_hotkeys(&mut self, bindings: &[Binding]) -> HotkeyReport {
        self.hotkeys.set_bindings(bindings)
    }

    fn set_menu_keys(&mut self, on: bool) {
        self.hotkeys.set_menu_keys(on);
    }

    fn menu_keys_follow_focus(&self) -> bool {
        true
    }

    fn set_typing_keys(&mut self, on: bool) {
        self.hotkeys.set_typing_keys(on);
    }

    fn copy_item(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("omnikey") {
            return false;
        }
        self.teclado("omnikey").is_some_and(Keyboard::copy_item)
    }

    fn copy_item_for_price(&mut self, accel: &str, keep: bool) -> bool {
        if !self.com_o_jogo_em_foco("checagem de preço") {
            return false;
        }
        self.teclado("checagem de preço").is_some_and(|teclado| teclado.copy_item_for_price(accel, keep))
    }

    /// Só o estado dos modificadores do atalho, perguntado ao Windows na hora: nenhuma tecla é lida nem guardada.
    fn holding(&mut self, accel: &str) -> bool {
        let Some(chord) = Chord::parse(accel) else { return false };
        let apertada = gde_win32::input::key_down;
        (chord.ctrl && apertada(vk::CTRL))
            || (chord.alt && apertada(vk::ALT))
            || (chord.shift && apertada(vk::SHIFT))
            || (chord.meta && (apertada(vk::META) || apertada(VK_RWIN)))
    }

    fn chat_paste(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("macro de chat") {
            return false;
        }
        self.teclado("macro de chat").is_some_and(Keyboard::chat_paste)
    }

    fn search_paste(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("busca do vendedor") {
            return false;
        }
        self.teclado("busca do vendedor").is_some_and(Keyboard::search_paste)
    }

    fn clipboard_text(&mut self) -> Option<String> {
        // A leitura só acontece com o jogo em foco: é o que liga o que o app lê a uma ação do jogador dentro do jogo.
        if !self.foreground().poe_focused {
            return None;
        }
        self.clipboard.text()
    }

    fn set_clipboard_text(&mut self, text: &str) -> bool {
        self.clipboard.set_text(text)
    }

    /// Segundos sem tecla nem mouse, em qualquer programa (`GetLastInputInfo`, o `powerMonitor.getSystemIdleTime()` do
    /// Electron). Só o tempo: nada diz qual tecla.
    fn idle_seconds(&mut self) -> Option<f64> {
        gde_win32::input::idle_millis().map(|ms| f64::from(ms) / 1000.0)
    }
}

/// A tecla do Windows da direita (a da esquerda é o [`vk::META`]).
const VK_RWIN: u16 = 0x5C;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::PastaDeTeste;
    use crate::platform::FocusSource;

    /// A pasta vem primeiro para sair por último. **Nenhum teste manda tecla**: o teclado nem chega a nascer.
    fn plataforma() -> (PastaDeTeste, WindowsPlatform, Receiver<HotkeyFired>) {
        let pasta = PastaDeTeste::nova("plat-win");
        let (plataforma, atalhos) = WindowsPlatform::assemble(pasta.log(), None);
        (pasta, plataforma, atalhos)
    }

    #[test]
    fn a_camada_sobe_e_responde_com_ou_sem_o_jogo() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        assert_eq!(plataforma.name(), "windows");
        let foco = plataforma.foreground();
        assert!(foco.available);
        assert_eq!(foco.source, FocusSource::Win32);
        assert_eq!(foco.poe_focused, foco.via != Strategy::None, "em foco só por alguma regra");
        assert!(plataforma.copies().is_some());
        assert!(plataforma.idle_seconds().is_some());
    }

    #[test]
    fn envio_de_tecla_sem_teclado_ou_sem_o_jogo_e_recusado() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        assert!(plataforma.keyboard.is_none(), "sem isto, com o jogo em foco, a tecla sairia de verdade");
        assert!(!plataforma.copy_item());
        assert!(!plataforma.chat_paste());
        assert!(!plataforma.search_paste());
        let foco = plataforma.foreground();
        if !foco.poe_focused {
            assert!(plataforma.clipboard_text().is_none(), "a leitura também é só com o jogo em foco");
        }
    }

    #[test]
    fn o_jogo_em_foco_e_um_jogo_aberto() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        if plataforma.foreground().poe_focused {
            assert_eq!(plataforma.game_window_exists(), Some(true));
        } else {
            assert!(plataforma.game_window_exists().is_some());
        }
        if let Some(lugar) = plataforma.game_place() {
            assert!(lugar.screen.width > 0 && lugar.screen.height > 0, "{lugar:?}");
        }
    }

    /// A chave da Steam já foi escrita sem as barras, e a pasta do registro nunca era achada.
    #[test]
    fn a_chave_da_steam_tem_as_barras() {
        assert_eq!(STEAM_KEY.split('\\').collect::<Vec<_>>(), ["Software", "Valve", "Steam"]);
    }

    #[test]
    fn o_titulo_escolhido_pelo_jogador_chega_ao_casamento() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        plataforma.set_extra_title("GeForce NOW");
        assert_eq!(plataforma.matcher.match_game("Chrome_WidgetWin_1", "jogando GeForce NOW"), Strategy::PlayerTitle);
        assert!(!plataforma.holding(""), "atalho vazio não segura nada");
    }
}
