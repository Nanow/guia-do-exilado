//! A camada Linux: o trait [`Platform`] implementado com o que foi medido nesta máquina.
//!
//! Cada parte mora no seu arquivo, um por arquivo do app em Electron (a tabela está em
//! [`crate::platform`]). Aqui só se junta tudo e se escolhe a ordem das tentativas:
//!
//! | Pergunta | 1ª tentativa | Reserva |
//! | --- | --- | --- |
//! | Quem está em foco? | XWayland (`x11rb`) — o jogo roda como cliente X11 sob Proton | nenhuma: sem X, o app segue sem detecção de foco (como no Windows sem o `user32`) |
//! | Existe janela do jogo? | XWayland | `ext_foreign_toplevel_list_v1` do compositor |
//! | Enviar tecla | `/dev/uinput` | `zwp_virtual_keyboard_v1` (não portado: o uinput foi medido de ponta a ponta) |
//! | Onde o jogo está? | XWayland (RandR) | nenhuma: os overlays supõem um monitor 1080p |
//! | Onde o mouse está? | XWayland (em cima do jogo) | nenhuma: o overlay abre no meio da tela |
//! | Copiaram algo? | XFixes: conta as cópias sem ler nenhuma | nenhuma: só a omnikey lê |
//! | Receber atalho | evdev, com o filtro da regra de privacidade | o jogador registra no compositor (`--acao <id>`) |
//!
//! Este módulo também é o [`crate::os`] do Linux: as funções que todo sistema oferece com os mesmos nomes
//! ([`prepare_process`](crate::linux::prepare_process), [`can_raise_windows`](crate::linux::can_raise_windows),
//! `programs`, `access`, `setup`) estão aqui, e o resto do crate as chama sem saber em qual sistema está.

pub mod access;
pub mod environment;
pub mod focus;
pub mod hotkeys;
pub mod keyboard;
pub mod keymap;
pub mod layer;
pub mod programs;
pub mod setup;
pub mod toplevel;
pub mod tray;

/// Antes de qualquer thread e de a placa de vídeo ser aberta: escolhe o driver de vídeo e pode recomeçar o processo com
/// ele ([`environment::ensure`]).
pub fn prepare_process() {
    environment::ensure();
}

/// O app consegue desminimizar uma janela dele e trazê-la para a frente? No Wayland, não: o protocolo não tem o pedido,
/// e as funções da biblioteca de janelas são vazias. A pergunta é a mesma que a biblioteca faz para escolher entre
/// Wayland e X11.
pub fn can_raise_windows() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    !(set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET"))
}

/// No Linux o idioma vem das variáveis de ambiente (`LANG` e as parecidas), que [`crate::system::system_lang`] já lê.
pub fn ui_language() -> Option<String> {
    None
}

/// As pastas onde o jogo pode estar: as da Steam no Linux e os prefixos Wine/Proton ([`crate::poe_paths::game_folders`]).
pub fn game_folders(home: &std::path::Path) -> Vec<std::path::PathBuf> {
    crate::poe_paths::game_folders(home)
}

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use gde_core::overlay::Point;

use crate::game_window::{GameMatcher, Host};
use crate::keys::Chord;
use crate::log::DebugLog;
use crate::platform::{
    Binding, Copies, Foreground, GamePlace, HotkeyFired, HotkeyMode, HotkeyReport, Platform, Strategy,
};

use crate::clipboard::Clipboard;
use focus::X11Focus;
use hotkeys::Listener;
use keyboard::Keyboard;
use toplevel::Toplevels;

/// De quanto em quanto tempo se tenta ligar de novo ao X, depois de a conexão cair.
const X11_RETRY: Duration = Duration::from_secs(5);

pub struct LinuxPlatform {
    matcher: GameMatcher,
    x11: Option<X11Focus>,
    x11_retry_em: Instant,
    /// Só nasce se o X11 não responder: é reserva, não caminho principal.
    toplevels: Option<Toplevels>,
    toplevels_tentado: bool,
    keyboard: Option<Keyboard>,
    hotkeys: Listener,
    clipboard: Clipboard,
    log: DebugLog,
    /// Último foco visto, para registrar só quando muda (como o app em Electron faz).
    ultimo: Foreground,
}

impl LinuxPlatform {
    /// Monta a camada e devolve por onde os atalhos chegam.
    ///
    /// Nada aqui derruba o app: cada peça que faltar vira uma linha no `debug.log` e uma função
    /// que recusa. Um Linux sem `/dev/uinput` gravável ainda roda o Guia — só não envia tecla.
    pub fn start(log: DebugLog, mode: HotkeyMode) -> (Self, Receiver<HotkeyFired>) {
        let keyboard = match Keyboard::start(log.clone()) {
            Ok(teclado) => Some(teclado),
            Err(err) => {
                log.line(&format!(
                    "sem envio de tecla ({err}); /dev/uinput precisa ser gravável pelo jogador"
                ));
                None
            }
        };
        Self::assemble(log, mode, keyboard)
    }

    /// A camada, com o teclado virtual que vier (os testes não criam nenhum).
    fn assemble(log: DebugLog, mode: HotkeyMode, keyboard: Option<Keyboard>) -> (Self, Receiver<HotkeyFired>) {
        let x11 = X11Focus::connect();
        if x11.is_none() {
            log.line("sem X11/XWayland: a detecção de foco fica indisponível (o app assume o jogo em foco)");
        }
        let (hotkeys, atalhos) = Listener::start(log.clone(), mode);
        let plataforma = Self {
            matcher: GameMatcher::new(Host::Linux),
            x11,
            x11_retry_em: Instant::now(),
            toplevels: None,
            toplevels_tentado: false,
            keyboard,
            hotkeys,
            clipboard: Clipboard::new(log.clone()),
            log,
            ultimo: Foreground::default(),
        };
        (plataforma, atalhos)
    }

    /// Registra os atalhos das Configurações.
    pub fn hotkey_mode(&self) -> HotkeyMode {
        self.hotkeys.mode()
    }

    /// Segundos sem atividade de teclado (o "pausar por inatividade" do cronômetro). `None` quando
    /// esta máquina não sabe dizer.
    pub fn idle_seconds(&self) -> Option<f64> {
        self.hotkeys.idle_seconds()
    }

    /// Só envia tecla com o jogo em foco. É a regra que vale para todo envio: uma tecla do
    /// jogador, dentro do jogo, vira uma tecla nossa.
    fn com_o_jogo_em_foco(&mut self, acao: &str) -> bool {
        let foco = self.foreground();
        if foco.poe_focused {
            return true;
        }
        self.log.line(&format!("{acao} recusado: o PoE 2 não está em foco"));
        false
    }

    fn teclado(&self, acao: &str) -> Option<&Keyboard> {
        match &self.keyboard {
            Some(teclado) => Some(teclado),
            None => {
                self.log.line(&format!("{acao} recusado: sem teclado virtual"));
                None
            }
        }
    }
}

impl Platform for LinuxPlatform {
    fn name(&self) -> &'static str {
        "linux"
    }

    fn foreground(&mut self) -> Foreground {
        if self.x11.is_none() && self.x11_retry_em.elapsed() > X11_RETRY {
            // O XWayland pode subir depois do app (ele nasce com o primeiro cliente X11).
            self.x11_retry_em = Instant::now();
            self.x11 = X11Focus::connect();
            if self.x11.is_some() {
                self.log.line("XWayland respondeu: detecção de foco no ar");
            }
        }

        let foco = match self.x11.as_ref().and_then(|x11| x11.foreground(&self.matcher)) {
            Some(foco) => foco,
            None => {
                if self.x11.is_some() {
                    self.log.line("a conexão com o X caiu; tentando de novo em instantes");
                    self.x11 = None;
                }
                Foreground::default()
            }
        };

        if foco.poe_focused != self.ultimo.poe_focused
            || foco.via != self.ultimo.via
            || foco.available != self.ultimo.available
        {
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

        // O filtro dos atalhos precisa saber disto: é a outra metade da regra do evdev.
        self.hotkeys.set_game_focused(foco.poe_focused);
        foco
    }

    fn game_window_exists(&mut self) -> Option<bool> {
        if let Some(resposta) = self.x11.as_ref().and_then(|x11| x11.game_window_exists(&self.matcher)) {
            if resposta {
                return Some(true);
            }
            // O X11 respondeu "não vi": vale conferir com o compositor, porque uma janela nativa
            // Wayland não aparece na lista de clientes X11.
        }
        if !self.toplevels_tentado {
            self.toplevels_tentado = true;
            self.toplevels = Toplevels::connect();
            if self.toplevels.is_none() {
                self.log.line("compositor sem ext_foreign_toplevel_list_v1: sem a reserva de lista de janelas");
            }
        }
        match self.toplevels.as_mut() {
            Some(lista) => Some(lista.game_window_exists(&self.matcher)),
            // Nem X11 nem compositor: o app não sabe, e não avisa nada (como o `null` de hoje).
            None => self.x11.as_ref().and_then(|x11| x11.game_window_exists(&self.matcher)),
        }
    }

    fn game_place(&mut self) -> Option<GamePlace> {
        self.x11.as_ref().and_then(|x11| x11.game_place(&self.matcher))
    }

    fn cursor(&mut self) -> Option<Point> {
        self.x11.as_ref().and_then(X11Focus::cursor)
    }

    fn copies(&mut self) -> Option<Copies> {
        self.x11.as_mut().and_then(X11Focus::copies)
    }

    fn set_extra_title(&mut self, title: &str) {
        self.matcher.set_extra_title(title);
    }

    fn set_hotkeys(&mut self, bindings: &[Binding]) -> HotkeyReport {
        self.hotkeys.set_bindings(bindings)
    }

    fn copy_item(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("omnikey") {
            return false;
        }
        self.teclado("omnikey").is_some_and(|teclado| teclado.copy_item())
    }

    fn holding(&mut self, accel: &str) -> bool {
        let (Some(chord), Some(mask)) = (Chord::parse(accel), self.x11.as_ref().and_then(X11Focus::modifier_mask))
        else {
            return false;
        };
        let held = |bit: u16| mask & bit != 0;
        (chord.shift && held(1)) || (chord.ctrl && held(4)) || (chord.alt && held(8)) || (chord.meta && held(64))
    }

    fn copy_item_for_price(&mut self, accel: &str, keep: bool) -> bool {
        if !self.com_o_jogo_em_foco("checagem de preço") {
            return false;
        }
        self.teclado("checagem de preço")
            .is_some_and(|teclado| teclado.copy_item_for_price(accel, keep))
    }

    fn chat_paste(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("macro de chat") {
            return false;
        }
        self.teclado("macro de chat").is_some_and(|teclado| teclado.chat_paste())
    }

    fn search_paste(&mut self) -> bool {
        if !self.com_o_jogo_em_foco("busca do vendedor") {
            return false;
        }
        self.teclado("busca do vendedor").is_some_and(|teclado| teclado.search_paste())
    }

    fn clipboard_text(&mut self) -> Option<String> {
        // A leitura só acontece com o jogo em foco (ou sem detecção de foco nesta máquina):
        // é o que liga o que o app lê a uma ação do jogador dentro do jogo.
        let foco = self.foreground();
        if !foco.poe_focused {
            return None;
        }
        self.clipboard.text()
    }

    fn set_clipboard_text(&mut self, text: &str) -> bool {
        self.clipboard.set_text(text)
    }

    fn idle_seconds(&mut self) -> Option<f64> {
        self.hotkeys.idle_seconds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::PastaDeTeste;
    use crate::platform::FocusSource;

    /// A pasta vem primeiro para sair por último, depois de tudo o que escreve nela.
    fn plataforma() -> (PastaDeTeste, LinuxPlatform, Receiver<HotkeyFired>) {
        let pasta = PastaDeTeste::nova("plat");
        // Modo do compositor: o teste não abre `/dev/input` nem fica ouvindo o teclado do autor.
        // **Nenhum teste manda tecla**, e o teclado virtual nem chega a nascer: com o jogo aberto e em foco a
        // recusa não acontece, e um teste já mandou `Ctrl+Alt+C` para o jogo de verdade. Mais uma linha e teria
        // colado a área de transferência do jogador no chat.
        let (plataforma, atalhos) = LinuxPlatform::assemble(pasta.log(), HotkeyMode::Compositor, None);
        (pasta, plataforma, atalhos)
    }

    #[test]
    fn a_camada_sobe_e_responde_com_ou_sem_o_jogo() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        assert_eq!(plataforma.name(), "linux");

        let foco = plataforma.foreground();
        // O autor pode estar jogando enquanto os testes rodam: o que se cobra é a coerência da resposta.
        if foco.available {
            assert_eq!(foco.source, FocusSource::X11);
            assert_eq!(foco.poe_focused, foco.via != Strategy::None, "em foco só por alguma regra");
        } else {
            assert!(foco.poe_focused, "sem detecção, o app assume o jogo em foco");
        }
        // Duas leituras seguidas não podem brigar entre si.
        assert_eq!(plataforma.foreground().available, foco.available);
    }

    #[test]
    fn envio_de_tecla_sem_o_jogo_em_foco_e_recusado() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        assert!(plataforma.keyboard.is_none(), "sem isto, com o jogo em foco, a tecla sairia de verdade");
        assert!(!plataforma.copy_item());
        assert!(!plataforma.chat_paste());
        assert!(!plataforma.search_paste());

        // A recusa pelo foco só se confere com outra janela na frente.
        let foco = plataforma.foreground();
        if foco.available && !foco.poe_focused {
            assert!(!plataforma.com_o_jogo_em_foco("teste"), "a omnikey só age com o jogo em foco");
            assert!(plataforma.clipboard_text().is_none(), "a leitura também é só com o jogo em foco");
        }
    }

    #[test]
    fn a_pergunta_do_jogo_aberto_tem_resposta_coerente() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        // O jogo em foco é um jogo aberto. Fora de foco, pode estar aberto ou não.
        let foco = plataforma.foreground();
        if foco.available && foco.poe_focused {
            assert_eq!(plataforma.game_window_exists(), Some(true));
        } else {
            let _ = plataforma.game_window_exists();
        }
    }

    #[test]
    fn o_lugar_do_jogo_e_um_monitor_de_verdade() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        // Sem X na sessão não há resposta; com X, é um monitor com tamanho e nome.
        if let Some(lugar) = plataforma.game_place() {
            assert!(lugar.screen.width > 0 && lugar.screen.height > 0, "{lugar:?}");
        }
    }

    #[test]
    fn o_titulo_escolhido_pelo_jogador_chega_ao_casamento() {
        let (_pasta, mut plataforma, _atalhos) = plataforma();
        plataforma.set_extra_title("GeForce NOW");
        assert_eq!(
            plataforma.matcher.match_game("nvidia", "jogando GeForce NOW"),
            Strategy::PlayerTitle
        );
    }
}
