//! Quem está na frente no Windows, onde o jogo está, o mouse e as cópias: o `foregroundInfo()`, o `gameWindowExists()` e
//! o `getGameBounds()` do `electron/win32.cjs`, pelas consultas do `gde-win32`.
//!
//! A regra que reconhece o jogo é a mesma dos dois sistemas ([`crate::game_window`]). O executável dono da janela (a
//! exceção do `OpenProcess`, `docs/POLITICAS_GGG.md`) só é pedido quando a classe e o título não bastaram, uma vez por
//! janela, e nunca vai para o `debug.log`.

use std::collections::HashMap;
use std::path::PathBuf;

use gde_core::overlay::{Point, Screen};
use gde_win32::window::{Bounds, WindowInfo};

use crate::game_window::{GameMatcher, WINDOWS_CLASS};
use crate::platform::{Copies, FocusSource, Foreground, GamePlace};

/// Mais janelas que isto na memória e a lista recomeça (cada janela nova na frente acrescenta uma).
const EXE_CACHE_MAX: usize = 64;

/// O que uma leitura do foco viu.
#[derive(Debug, Clone)]
pub struct Seen {
    /// Com o [`Foreground::ours`]: a janela da frente é do Guia (a principal ou um overlay, os dois processos são o
    /// mesmo programa).
    pub foreground: Foreground,
    /// A janela da frente (0 = nenhuma).
    pub window: isize,
    /// O processo dela (0 = nenhum).
    pub pid: u32,
}

pub struct Win32Focus {
    /// O executável de cada janela já consultada. A chave é a janela com o processo, e não só o processo: o Windows dá
    /// o número de um processo que acabou a outro que nasce, e sem a janela o programa novo herdaria o nome do velho
    /// (outro programa tratado como o jogo, ou como o Guia). As janelas de um processo acabam junto com ele.
    exes: HashMap<(isize, u32), Option<String>>,
    /// O deste programa, para reconhecer as janelas do Guia.
    own_exe: Option<PathBuf>,
    /// O número da área de transferência da última conferência, e o processo do jogo visto por último.
    sequence: u32,
    copies: Copies,
    game_pid: u32,
    /// O jogo estava na frente na última leitura do foco.
    game_in_front: bool,
}

impl Default for Win32Focus {
    fn default() -> Self {
        Self::new()
    }
}

impl Win32Focus {
    pub fn new() -> Self {
        Self {
            exes: HashMap::new(),
            own_exe: std::env::current_exe().ok(),
            sequence: gde_win32::system::clipboard_sequence(),
            copies: Copies::default(),
            game_pid: 0,
            game_in_front: false,
        }
    }

    /// O executável dono da janela, uma consulta por janela.
    fn exe(&mut self, window: isize, pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        if self.exes.len() > EXE_CACHE_MAX {
            self.exes.clear();
        }
        self.exes.entry((window, pid)).or_insert_with(|| gde_win32::process::image_path(pid)).clone()
    }

    fn is_ours(&mut self, window: isize, pid: u32) -> bool {
        if pid == std::process::id() {
            return true;
        }
        let Some(own) = self.own_exe.clone() else { return false };
        self.exe(window, pid).is_some_and(|exe| same_file(&exe, &own))
    }

    /// Quem está na frente, e por qual regra o jogo foi reconhecido.
    pub fn foreground(&mut self, matcher: &GameMatcher) -> Seen {
        let Some(janela) = gde_win32::window::foreground() else {
            // Nenhuma janela na frente (a área de trabalho, a troca de janela): não é o jogo.
            self.game_in_front = false;
            return Seen {
                foreground: Foreground::other_window(FocusSource::Win32, String::new(), String::new()),
                window: 0,
                pid: 0,
            };
        };
        let mut via = matcher.match_game(&janela.class, &janela.title);
        let mut ours = false;
        if !via.matched() {
            ours = self.is_ours(janela.handle, janela.pid);
            if !ours {
                let exe = self.exe(janela.handle, janela.pid);
                via = matcher.match_exe(exe.as_deref(), &janela.title);
            }
        }
        if via.matched() {
            self.game_pid = janela.pid;
        }
        self.game_in_front = via.matched();
        Seen {
            foreground: Foreground {
                available: true,
                poe_focused: via.matched(),
                via,
                source: FocusSource::Win32,
                title: janela.title,
                class: janela.class,
                ours,
            },
            window: janela.handle,
            pid: janela.pid,
        }
    }

    /// A janela do jogo, aberta mesmo sem foco: pela classe (o `FindWindowW` da 0.6.0) e, se não achar, pela regra
    /// inteira nas janelas visíveis (o jogo reconhecido pelo título, como no GeForce NOW).
    pub fn game_window(&self, matcher: &GameMatcher) -> Option<WindowInfo> {
        if let Some(janela) = gde_win32::window::find_by_class(WINDOWS_CLASS) {
            return Some(janela);
        }
        gde_win32::window::visible_windows()
            .into_iter()
            .find(|janela| matcher.match_game(&janela.class, &janela.title).matched())
    }

    /// Em que monitor o jogo está; sem o jogo, o monitor principal.
    pub fn game_place(&self, matcher: &GameMatcher) -> Option<GamePlace> {
        let janela = self.game_window(matcher);
        let monitor = match &janela {
            Some(janela) => gde_win32::system::monitor_of(janela.handle),
            None => gde_win32::system::primary_monitor(),
        }?;
        let area = janela.as_ref().and_then(|janela| gde_win32::window::bounds(janela.handle));
        Some(GamePlace {
            monitor: monitor.name,
            screen: screen(monitor.bounds),
            fullscreen: area.is_some_and(|area| covers(area, monitor.bounds)),
        })
    }

    pub fn cursor() -> Option<Point> {
        gde_win32::input::cursor().map(|(x, y)| Point { x, y })
    }

    /// As cópias, **sem ler nenhuma**: o Windows soma um número a cada cópia, e diz qual processo copiou por último. Só
    /// as do processo do jogo contam como do lado do jogo: o que o jogador copia no navegador nunca abre a leitura.
    ///
    /// Quem copia sem janela dona fica sem dono para o Windows. Não se sabe se o jogo copia assim; para a cópia dele não
    /// se perder, uma cópia sem dono feita com o jogo na frente também conta.
    pub fn copies(&mut self) -> Copies {
        let agora = gde_win32::system::clipboard_sequence();
        if agora != self.sequence {
            let novas = u64::from(agora.wrapping_sub(self.sequence));
            self.sequence = agora;
            self.copies.all = self.copies.all.wrapping_add(novas);
            let do_jogo = match gde_win32::system::clipboard_owner_pid() {
                Some(dono) => self.game_pid != 0 && dono == self.game_pid,
                None => self.game_in_front,
            };
            if do_jogo {
                self.copies.game_side = self.copies.game_side.wrapping_add(1);
            }
        }
        self.copies
    }

    /// O processo do jogo visto por último na frente (0 = ainda não).
    pub fn game_pid(&self) -> u32 {
        self.game_pid
    }
}

fn screen(bounds: Bounds) -> Screen {
    Screen { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height }
}

/// A janela cobre o monitor inteiro (tela cheia ou janela sem bordas do tamanho dele).
fn covers(area: Bounds, monitor: Bounds) -> bool {
    area.x <= monitor.x
        && area.y <= monitor.y
        && area.x + area.width >= monitor.x + monitor.width
        && area.y + area.height >= monitor.y + monitor.height
}

/// O mesmo arquivo, sem diferença de maiúsculas (o Windows não as diferencia nos caminhos).
fn same_file(exe: &str, own: &std::path::Path) -> bool {
    own.to_str().is_some_and(|own| own.eq_ignore_ascii_case(exe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_window::Host;

    #[test]
    fn a_janela_que_cobre_o_monitor_e_tela_cheia() {
        let monitor = Bounds { x: 1920, y: 0, width: 2560, height: 1440 };
        assert!(covers(monitor, monitor));
        assert!(covers(Bounds { x: 1910, y: -10, width: 2580, height: 1460 }, monitor), "a borda passa um pouco");
        assert!(!covers(Bounds { x: 1920, y: 0, width: 2560, height: 1400 }, monitor), "a barra de tarefas à vista");
    }

    #[test]
    fn o_proprio_guia_e_reconhecido_pelo_programa() {
        let mut foco = Win32Focus::new();
        assert!(foco.is_ours(0, std::process::id()));
        assert!(same_file(r"C:\APPS\GUIA.EXE", std::path::Path::new(r"C:\Apps\guia.exe")));
        assert!(!same_file(r"C:\Apps\outro.exe", std::path::Path::new(r"C:\Apps\guia.exe")));
    }

    /// O número de um processo que acabou volta noutro: a janela nova não herda o programa da velha.
    #[test]
    fn o_numero_reaproveitado_nao_herda_o_programa() {
        let mut foco = Win32Focus::new();
        // Um número alto, que nenhum processo desta máquina tem, com o nome do jogo guardado para a janela 1.
        let pid = 0x7FFF_FFF0;
        foco.exes.insert((1, pid), Some(r"C:\Jogo\PathOfExile.exe".into()));
        assert_eq!(foco.exe(1, pid).as_deref(), Some(r"C:\Jogo\PathOfExile.exe"), "a mesma janela usa o guardado");
        assert_eq!(foco.exe(2, pid), None, "a janela nova pergunta de novo ao Windows");
    }

    /// O teste roda com qualquer janela na frente (ou nenhuma, num serviço da CI): o que se cobra é a coerência.
    #[test]
    fn a_leitura_do_foco_e_coerente() {
        let mut foco = Win32Focus::new();
        let visto = foco.foreground(&GameMatcher::new(Host::Windows));
        assert!(visto.foreground.available);
        assert_eq!(visto.foreground.source, FocusSource::Win32);
        assert_eq!(visto.foreground.poe_focused, visto.foreground.via.matched());
        assert!(!(visto.foreground.ours && visto.foreground.poe_focused));
        let antes = foco.copies();
        assert!(foco.copies().all >= antes.all);
        if let Some(lugar) = foco.game_place(&GameMatcher::new(Host::Windows)) {
            assert!(lugar.screen.width > 0 && lugar.screen.height > 0, "{lugar:?}");
        }
    }
}
