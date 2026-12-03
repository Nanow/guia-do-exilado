//! Qual janela está em primeiro plano, e se ela é o Path of Exile 2.
//!
//! Porte de `foregroundInfo()`, `matchGame()` e `gameWindowExists()` do `electron/win32.cjs`.
//!
//! **Caminho medido (§2 do plano):** com o jogo aberto pelo Steam/Proton, a janela é um cliente
//! **XWayland** e o X11 clássico responde tudo — `WM_CLASS` = `steam_app_2694490`, `_NET_WM_NAME`
//! = `Path of Exile 2`. Por isso o `x11rb` (MIT) vem primeiro; o protocolo do COSMIC ficaria só
//! para um compositor sem XWayland, e o crate pronto dele é GPL-3.
//!
//! Detalhe que ajuda: quando um app **nativo Wayland** está em foco, `_NET_ACTIVE_WINDOW` devolve
//! `0x0`. A leitura distingue "jogo em foco" de "qualquer outra coisa em foco" sem ambiguidade.
//!
//! Só lê propriedade de janela. Nunca abre o processo do jogo, nunca lê memória.

use std::sync::{Mutex, OnceLock};

use gde_core::overlay::{Point, Screen};
use regex::Regex;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use crate::platform::{Copies, FocusSource, Foreground, GamePlace, Strategy};

/// Classe X11 da janela do jogo sob Proton: `steam_app_<appid>`, medido com o jogo rodando.
const STEAM_CLASS: &str = "steam_app_2694490";

/// Título da janela do jogo.
const GAME_TITLE: &str = "path of exile 2";

/// Título do PoE 1, que **não** é o jogo deste app.
const POE1_TITLE: &str = "path of exile";

/// Aba de navegador ou vídeo com o nome do jogo no título não é o jogo. Mesma lista do app atual.
fn re_browser() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(google chrome|microsoft.{0,2}edge|mozilla firefox|brave|opera|vivaldi|chromium|\barc\b|youtube|twitch|discord|reddit|\bpáginas?\b|\bpages?\b)",
        )
        .expect("padrão fixo")
    })
}

/// Nomes de executável do cliente (mesma lista do app atual, que é a do PoE Overlay).
fn re_poe_exe() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^pathofexile(_x64)?(steam|egs)?(_kg)?\.exe$").expect("padrão fixo"))
}

/// Reconhece a janela do jogo, da regra mais exata para a mais tolerante.
///
/// A cascata é a do `matchGame()` de hoje com uma variante Linux na frente: aqui a classe é
/// `steam_app_<appid>`, não `POEWindowClass`, e o nome do processo (`Main`, sob Proton) não serve
/// para nada — vale classe + título.
#[derive(Debug, Clone, Default)]
pub struct GameMatcher {
    /// Texto que o jogador escolheu nas Configurações (`window.gameTitle`), em minúsculas.
    extra_title: String,
}

impl GameMatcher {
    pub fn set_extra_title(&mut self, text: &str) {
        self.extra_title = text.trim().to_lowercase();
    }

    /// Qual regra reconheceu o jogo nesta janela.
    pub fn match_game(&self, class: &str, title: &str) -> Strategy {
        let classe = class.to_lowercase();
        let titulo_cru = title.trim();
        let titulo = titulo_cru.to_lowercase();
        let navegador = re_browser().is_match(titulo_cru);
        let classe_steam = classe.contains(STEAM_CLASS);

        if classe_steam && titulo == GAME_TITLE {
            return Strategy::ClassAndTitle;
        }
        // Classe do Steam com título traduzido ou vazio: ainda é a janela do jogo.
        if classe_steam {
            return Strategy::SteamClass;
        }
        if !self.extra_title.is_empty() && titulo.contains(&self.extra_title) && !navegador {
            return Strategy::PlayerTitle;
        }
        // Título do PoE 2 em outra classe (cliente da GGG sob Wine, streaming). O título do jogo é
        // curto e não tem marca de navegador.
        if titulo.starts_with(GAME_TITLE) && titulo_cru.chars().count() <= 60 && !navegador {
            return Strategy::TitleOnly;
        }
        // Classe do cliente com título diferente do esperado. O PoE 1 se chama só "Path of Exile".
        if (classe.contains("pathofexile") || classe.contains("poewindowclass")) && titulo != POE1_TITLE {
            return Strategy::ClassOnly;
        }
        Strategy::None
    }

    /// Os testes: a mesma regra, lendo o `/proc` na hora.
    #[cfg(test)]
    fn match_by_exe(&self, pid: u32, title: &str) -> Strategy {
        self.match_exe_name(process_exe_name(pid).as_deref(), title)
    }

    /// Último recurso: o nome do executável dono da janela, lido do `/proc` (o [`ExeCache`] evita ler a cada pulso).
    ///
    /// O conteúdo lido do `/proc` serve só para esta comparação e **não** vai para o `debug.log`:
    /// a linha de comando de um processo pode ter caminho pessoal dentro.
    fn match_exe_name(&self, nome: Option<&str>, title: &str) -> Strategy {
        let Some(nome) = nome else { return Strategy::None };
        if !re_poe_exe().is_match(nome) {
            return Strategy::None;
        }
        if title.trim().eq_ignore_ascii_case(POE1_TITLE) {
            return Strategy::None;
        }
        Strategy::Executable
    }
}

/// O nome do executável da última janela que estava na frente. Enquanto a mesma janela, do mesmo processo, fica na
/// frente, o `/proc` não é lido de novo: antes era lido a cada pulso (250 ms), como o app em Electron, que guardava
/// por janela, não fazia. Só em memória, e nunca vai para o log.
#[derive(Default)]
struct ExeCache(Mutex<Option<(Window, u32, Option<String>)>>);

impl ExeCache {
    fn name(&self, window: Window, pid: u32, read: impl FnOnce(u32) -> Option<String>) -> Option<String> {
        let mut guardado = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((janela, processo, nome)) = guardado.as_ref() {
            if *janela == window && *processo == pid {
                return nome.clone();
            }
        }
        let nome = read(pid);
        *guardado = Some((window, pid, nome.clone()));
        nome
    }
}

/// Nome do executável de um processo.
///
/// `/proc/<pid>/comm` corta em 15 caracteres, o que mutila `pathofexilesteam.exe`; então a leitura
/// começa pela linha de comando e só cai no `comm` se ela não existir.
fn process_exe_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    if let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) {
        let primeiro: Vec<u8> = cmdline.into_iter().take_while(|b| *b != 0).collect();
        let texto = String::from_utf8_lossy(&primeiro);
        let nome = texto.rsplit(['/', '\\']).next().unwrap_or("").trim().to_string();
        if !nome.is_empty() {
            return Some(nome);
        }
    }
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())
}

/// Um monitor, como o RandR o descreve.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Monitor {
    name: String,
    primary: bool,
    screen: Screen,
}

/// Em qual monitor está o centro da janela. Fora de todos (ou sem janela), o principal; sem principal,
/// o primeiro da lista.
fn monitor_of(monitors: &[Monitor], window: Option<Screen>) -> Option<&Monitor> {
    let inside = |monitor: &&Monitor| {
        window.is_some_and(|w| {
            let (x, y) = (w.x + w.width / 2, w.y + w.height / 2);
            let s = monitor.screen;
            x >= s.x && x < s.right() && y >= s.y && y < s.bottom()
        })
    };
    monitors
        .iter()
        .find(inside)
        .or_else(|| monitors.iter().find(|monitor| monitor.primary))
        .or_else(|| monitors.first())
}

/// A janela cobre o monitor inteiro? Janela maximizada **não** cobre: a barra do sistema fica de fora.
fn covers(window: Screen, monitor: Screen) -> bool {
    window.x <= monitor.x
        && window.y <= monitor.y
        && window.right() >= monitor.right()
        && window.bottom() >= monitor.bottom()
}

/// Leitura do X11/XWayland. Guarda a conexão e os átomos: eles não mudam enquanto a sessão vive.
pub struct X11Focus {
    conn: RustConnection,
    root: Window,
    net_active_window: u32,
    net_client_list: u32,
    net_wm_name: u32,
    net_wm_pid: u32,
    utf8_string: u32,
    net_wm_state: u32,
    net_wm_state_fullscreen: u32,
    net_supporting_wm_check: u32,
    /// Quantas vezes a área de transferência trocou de dono. `None` = este servidor não avisa.
    copies: Option<Copies>,
    exe_cache: ExeCache,
}

/// As duas janelas são do mesmo programa? No X11 o começo do número é do programa, e o resto é dele usar.
const fn same_client(a: Window, b: Window, mask: u32) -> bool {
    a != 0 && b != 0 && a & !mask == b & !mask
}

/// Pede ao servidor X um aviso a cada cópia nova. Só o aviso: o conteúdo não vem junto.
fn watch_copies(conn: &RustConnection, root: Window) -> Option<()> {
    conn.xfixes_query_version(5, 0).ok()?.reply().ok()?;
    let clipboard = atom(conn, "CLIPBOARD");
    if clipboard == 0 {
        return None;
    }
    conn.xfixes_select_selection_input(root, clipboard, SelectionEventMask::SET_SELECTION_OWNER)
        .ok()?
        .check()
        .ok()
}

impl X11Focus {
    /// Conecta ao servidor X (o XWayland da sessão). `None` quando não há X nenhum — aí o app cai
    /// para a reserva do Wayland.
    pub fn connect() -> Option<Self> {
        let (conn, tela) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(tela)?.root;
        let copies = watch_copies(&conn, root).map(|()| Copies::default());
        Some(Self {
            copies,
            exe_cache: ExeCache::default(),
            net_supporting_wm_check: atom(&conn, "_NET_SUPPORTING_WM_CHECK"),
            net_active_window: atom(&conn, "_NET_ACTIVE_WINDOW"),
            net_client_list: atom(&conn, "_NET_CLIENT_LIST"),
            net_wm_name: atom(&conn, "_NET_WM_NAME"),
            net_wm_pid: atom(&conn, "_NET_WM_PID"),
            utf8_string: atom(&conn, "UTF8_STRING"),
            net_wm_state: atom(&conn, "_NET_WM_STATE"),
            net_wm_state_fullscreen: atom(&conn, "_NET_WM_STATE_FULLSCREEN"),
            conn,
            root,
        })
    }

    /// Quem está em primeiro plano. `None` = a conexão morreu (o chamador reconecta).
    pub fn foreground(&self, matcher: &GameMatcher) -> Option<Foreground> {
        let ativa = self.window_prop(self.root, self.net_active_window)?.first().copied().unwrap_or(0);
        if ativa == 0 {
            // Nenhuma janela X11 em foco: ou é um app nativo Wayland, ou nada está aberto.
            return Some(Foreground::other_window(FocusSource::X11, String::new(), String::new()));
        }
        let classe = self.class_of(ativa);
        let titulo = self.title_of(ativa);
        let mut via = matcher.match_game(&classe, &titulo);
        if !via.matched() {
            let pid = self.pid_of(ativa);
            let nome = self.exe_cache.name(ativa, pid, process_exe_name);
            via = matcher.match_exe_name(nome.as_deref(), &titulo);
        }
        Some(Foreground {
            available: true,
            poe_focused: via.matched(),
            via,
            source: FocusSource::X11,
            title: titulo,
            class: classe,
        })
    }

    /// Existe janela do jogo aberta, mesmo sem foco? Varre a lista de clientes X11.
    pub fn game_window_exists(&self, matcher: &GameMatcher) -> Option<bool> {
        Some(self.game_window(matcher)?.is_some())
    }

    /// A janela do jogo. O `Option` de fora é a conexão: `None` = não deu para perguntar.
    fn game_window(&self, matcher: &GameMatcher) -> Option<Option<Window>> {
        let clientes = self.window_prop(self.root, self.net_client_list)?;
        Some(clientes.into_iter().find(|janela| {
            matcher.match_game(&self.class_of(*janela), &self.title_of(*janela)).matched()
        }))
    }

    /// Em que monitor o jogo está, e se ele o cobre inteiro. Sem o jogo, o monitor principal.
    pub fn game_place(&self, matcher: &GameMatcher) -> Option<GamePlace> {
        let janela = self.game_window(matcher)?;
        let area = janela.and_then(|janela| self.window_area(janela));
        let monitores = self.monitors()?;
        let monitor = monitor_of(&monitores, area)?;
        let fullscreen = janela.is_some_and(|janela| {
            self.is_fullscreen(janela) || area.is_some_and(|area| covers(area, monitor.screen))
        });
        Some(GamePlace { monitor: monitor.name.clone(), screen: monitor.screen, fullscreen })
    }

    /// Onde o mouse está, em pixels da área de trabalho.
    ///
    /// No Wayland o XWayland só vê o mouse em cima de janelas X11. O jogo é uma, então em cima dele a
    /// resposta vale; fora, é a última posição vista.
    pub fn cursor(&self) -> Option<Point> {
        let resposta = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some(Point { x: i32::from(resposta.root_x), y: i32::from(resposta.root_y) })
    }

    /// Os modificadores que o X vê apertados agora, na máscara do protocolo (Shift = 1, Ctrl = 4, Alt = 8,
    /// Super = 64). Vem na mesma resposta da posição do mouse: **nenhuma tecla é lida**, só o estado dos
    /// modificadores que o servidor já conhece (com o jogo em foco, os do jogo).
    pub fn modifier_mask(&self) -> Option<u16> {
        let resposta = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some(u16::from(resposta.mask))
    }

    /// Quantas cópias já aconteceram, **sem ler nenhuma**: só se conta que a seleção trocou de dono, e de que
    /// lado o dono está. `None` = não há como saber.
    pub fn copies(&mut self) -> Option<Copies> {
        let mut seen = self.copies?;
        loop {
            match self.conn.poll_for_event() {
                Ok(Some(Event::XfixesSelectionNotify(event))) => {
                    seen.all = seen.all.wrapping_add(1);
                    if event.owner != 0 && !self.is_bridge(event.owner) {
                        seen.game_side = seen.game_side.wrapping_add(1);
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                // A conexão caiu: quem reconecta é o foco, na próxima pergunta.
                Err(_) => return None,
            }
        }
        self.copies = Some(seen);
        Some(seen)
    }

    /// O dono da seleção é o próprio compositor, trazendo para o X11 o que um programa do Wayland copiou?
    ///
    /// Ele é o gerenciador de janelas do XWayland, e o X11 diz qual janela é dele. Duas janelas do mesmo
    /// programa dividem o começo do número.
    fn is_bridge(&self, owner: Window) -> bool {
        let manager = self
            .window_prop(self.root, self.net_supporting_wm_check)
            .and_then(|found| found.first().copied())
            .unwrap_or(0);
        same_client(owner, manager, self.conn.setup().resource_id_mask)
    }

    /// Os monitores ligados. Nunca a raiz inteira: com dois monitores ela é a soma dos dois.
    fn monitors(&self) -> Option<Vec<Monitor>> {
        let resposta = self.conn.randr_get_monitors(self.root, true).ok()?.reply().ok()?;
        let monitores = resposta.monitors.iter().map(|m| Monitor {
            name: self.atom_name(m.name),
            primary: m.primary,
            screen: Screen {
                x: i32::from(m.x),
                y: i32::from(m.y),
                width: i32::from(m.width),
                height: i32::from(m.height),
            },
        });
        Some(monitores.filter(|m| m.screen.width > 0 && m.screen.height > 0).collect())
    }

    /// O retângulo da janela na área de trabalho.
    fn window_area(&self, janela: Window) -> Option<Screen> {
        let tamanho = self.conn.get_geometry(janela).ok()?.reply().ok()?;
        let canto = self.conn.translate_coordinates(janela, self.root, 0, 0).ok()?.reply().ok()?;
        Some(Screen {
            x: i32::from(canto.dst_x),
            y: i32::from(canto.dst_y),
            width: i32::from(tamanho.width),
            height: i32::from(tamanho.height),
        })
    }

    fn is_fullscreen(&self, janela: Window) -> bool {
        self.net_wm_state_fullscreen != 0
            && self
                .prop32(janela, self.net_wm_state, u32::from(AtomEnum::ATOM))
                .is_some_and(|estados| estados.contains(&self.net_wm_state_fullscreen))
    }

    fn atom_name(&self, atomo: u32) -> String {
        self.conn
            .get_atom_name(atomo)
            .ok()
            .and_then(|pedido| pedido.reply().ok())
            .map(|resposta| String::from_utf8_lossy(&resposta.name).into_owned())
            .unwrap_or_default()
    }

    fn window_prop(&self, janela: Window, prop: u32) -> Option<Vec<u32>> {
        self.prop32(janela, prop, u32::from(AtomEnum::WINDOW))
    }

    /// Uma propriedade feita de números de 32 bits (lista de janelas, lista de átomos).
    fn prop32(&self, janela: Window, prop: u32, tipo: u32) -> Option<Vec<u32>> {
        if prop == 0 {
            return None;
        }
        let resposta = self
            .conn
            .get_property(false, janela, prop, tipo, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        Some(resposta.value32().map(|v| v.collect()).unwrap_or_default())
    }

    /// `WM_CLASS` são dois textos separados por `\0` (instância e classe). Os dois valem para o
    /// casamento, então viram um texto só.
    fn class_of(&self, janela: Window) -> String {
        self.text_prop(janela, u32::from(AtomEnum::WM_CLASS), u32::from(AtomEnum::STRING))
    }

    fn title_of(&self, janela: Window) -> String {
        let nome = self.text_prop(janela, self.net_wm_name, self.utf8_string);
        if !nome.is_empty() {
            return nome;
        }
        // Janela antiga sem `_NET_WM_NAME`: o `WM_NAME` ainda existe.
        self.text_prop(janela, u32::from(AtomEnum::WM_NAME), u32::from(AtomEnum::STRING))
    }

    fn text_prop(&self, janela: Window, prop: u32, tipo: u32) -> String {
        if prop == 0 {
            return String::new();
        }
        let Ok(pedido) = self.conn.get_property(false, janela, prop, tipo, 0, 2048) else {
            return String::new();
        };
        let Ok(resposta) = pedido.reply() else { return String::new() };
        String::from_utf8_lossy(&resposta.value).replace('\0', " ").trim().to_string()
    }

    fn pid_of(&self, janela: Window) -> u32 {
        if self.net_wm_pid == 0 {
            return 0;
        }
        self.conn
            .get_property(false, janela, self.net_wm_pid, u32::from(AtomEnum::CARDINAL), 0, 1)
            .ok()
            .and_then(|pedido| pedido.reply().ok())
            .and_then(|resposta| resposta.value32().and_then(|mut v| v.next()))
            .unwrap_or(0)
    }
}

fn atom(conn: &RustConnection, nome: &str) -> u32 {
    conn.intern_atom(false, nome.as_bytes())
        .ok()
        .and_then(|pedido| pedido.reply().ok())
        .map(|resposta| resposta.atom)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, primary: bool, x: i32, width: i32, height: i32) -> Monitor {
        Monitor { name: name.into(), primary, screen: Screen { x, y: 0, width, height } }
    }

    /// Com dois monitores, vale o que tem o centro da janela — não a soma dos dois.
    #[test]
    fn o_monitor_e_o_do_centro_da_janela_do_jogo() {
        let mesa = [monitor("DP-1", true, 0, 2560, 1440), monitor("HDMI-A-1", false, 2560, 1920, 1080)];
        let nome = |janela| monitor_of(&mesa, janela).map(|m| m.name.as_str());
        let em = |x, y| Some(Screen { x, y, width: 1000, height: 800 });
        assert_eq!(nome(em(100, 36)), Some("DP-1"));
        assert_eq!(nome(em(2700, 36)), Some("HDMI-A-1"));
        assert_eq!(nome(em(2300, 0)), Some("HDMI-A-1"), "atravessada: o centro decide");
        assert_eq!(nome(None), Some("DP-1"), "sem o jogo aberto, o principal");
        assert_eq!(nome(em(9000, 0)), Some("DP-1"), "fora de todos, o principal");
        assert!(monitor_of(&[], None).is_none());
    }

    /// A janela maximizada medida nesta máquina (2560x1404 em 0,36) não cobre o monitor: ali o clique
    /// chega ao HUD. Em tela cheia, não chega.
    #[test]
    fn so_a_tela_cheia_cobre_o_monitor() {
        let tela = Screen::new(2560, 1440);
        assert!(!covers(Screen { x: 0, y: 36, width: 2560, height: 1404 }, tela));
        assert!(covers(tela, tela));
        assert!(covers(Screen { x: -4, y: -4, width: 2568, height: 1448 }, tela));
        assert!(!covers(Screen::new(1920, 1080), tela));
    }

    #[test]
    fn reconhece_o_jogo_como_ele_aparece_nesta_maquina() {
        // Valores medidos com o PoE 2 aberto pelo Steam/Proton (§2 do plano).
        let matcher = GameMatcher::default();
        assert_eq!(
            matcher.match_game("steam_app_2694490 steam_app_2694490", "Path of Exile 2"),
            Strategy::ClassAndTitle
        );
    }

    #[test]
    fn classe_do_steam_com_titulo_estranho_ainda_e_o_jogo() {
        let matcher = GameMatcher::default();
        assert_eq!(matcher.match_game("steam_app_2694490", ""), Strategy::SteamClass);
        assert_eq!(matcher.match_game("steam_app_2694490", "Caminho do Exílio 2"), Strategy::SteamClass);
    }

    #[test]
    fn cliente_da_ggg_sob_wine_entra_pelo_titulo_ou_pela_classe() {
        let matcher = GameMatcher::default();
        assert_eq!(matcher.match_game("pathofexile.exe", "Path of Exile 2"), Strategy::TitleOnly);
        assert_eq!(matcher.match_game("pathofexile.exe", "qualquer coisa"), Strategy::ClassOnly);
        // PoE 1 não é este app.
        assert_eq!(matcher.match_game("pathofexile.exe", "Path of Exile"), Strategy::None);
    }

    #[test]
    fn aba_de_navegador_com_o_nome_do_jogo_nao_e_o_jogo() {
        let matcher = GameMatcher::default();
        for titulo in [
            "Path of Exile 2 1.0: tudo sobre - YouTube - Mozilla Firefox",
            "Path of Exile 2 build guide - Google Chrome",
            "Path of Exile 2 - Twitch",
        ] {
            assert_eq!(matcher.match_game("firefox", titulo), Strategy::None, "{titulo}");
        }
    }

    #[test]
    fn titulo_longo_nao_passa_pela_regra_do_titulo() {
        let matcher = GameMatcher::default();
        let longo = format!("Path of Exile 2 {}", "x".repeat(60));
        assert_eq!(matcher.match_game("sei-la", &longo), Strategy::None);
    }

    #[test]
    fn o_titulo_escolhido_pelo_jogador_vale_em_qualquer_classe() {
        let mut matcher = GameMatcher::default();
        matcher.set_extra_title("  GeForce NOW  ");
        assert_eq!(matcher.match_game("nvidia", "Jogando GeForce NOW"), Strategy::PlayerTitle);
        // Mas não numa aba de navegador.
        assert_eq!(matcher.match_game("firefox", "GeForce NOW - Google Chrome"), Strategy::None);
    }

    #[test]
    fn janela_qualquer_nao_e_o_jogo() {
        let matcher = GameMatcher::default();
        assert_eq!(matcher.match_game("code-oss", "projeto — Code"), Strategy::None);
        assert_eq!(matcher.match_game("", ""), Strategy::None);
    }

    #[test]
    fn o_nome_do_executavel_e_o_ultimo_recurso() {
        let matcher = GameMatcher::default();
        // O processo deste teste não é o jogo.
        assert_eq!(matcher.match_by_exe(std::process::id(), ""), Strategy::None);
        assert_eq!(matcher.match_by_exe(0, ""), Strategy::None);
        // A lista de nomes é a mesma do app atual.
        for nome in ["PathOfExile.exe", "PathOfExileSteam.exe", "pathofexile_x64egs.exe"] {
            assert!(re_poe_exe().is_match(nome), "{nome}");
        }
        for nome in ["Main", "steam.exe", "pathofexile"] {
            assert!(!re_poe_exe().is_match(nome), "{nome}");
        }
    }

    /// A mesma janela do mesmo processo não lê o `/proc` de novo; outra janela, ou outro processo na mesma janela, lê.
    #[test]
    fn o_nome_do_executavel_e_lido_uma_vez_por_janela() {
        let cache = ExeCache::default();
        let leituras = std::cell::Cell::new(0);
        let ler = |_: u32| {
            leituras.set(leituras.get() + 1);
            Some("PathOfExile.exe".to_owned())
        };
        for _ in 0..4 {
            assert_eq!(cache.name(0x80_0001, 42, ler).as_deref(), Some("PathOfExile.exe"));
        }
        assert_eq!(leituras.get(), 1);
        cache.name(0x80_0002, 42, ler);
        cache.name(0x80_0002, 43, ler);
        assert_eq!(leituras.get(), 3);
        let matcher = GameMatcher::default();
        assert_eq!(matcher.match_exe_name(Some("PathOfExileSteam.exe"), "Path of Exile 2"), Strategy::Executable);
        assert_eq!(matcher.match_exe_name(None, ""), Strategy::None);
    }

    #[test]
    fn o_nome_do_processo_deste_teste_e_legivel() {
        // Garante que a leitura do /proc funciona (sem imprimir o conteúdo).
        let nome = process_exe_name(std::process::id()).unwrap_or_default();
        assert!(!nome.is_empty(), "esperava algum nome de processo");
    }

    /// Com os números medidos num COSMIC: uma janela comum em 0x800000, e a do gerenciador em 0x200002.
    #[test]
    fn a_copia_do_jogo_nao_se_confunde_com_a_do_compositor() {
        const MASK: u32 = 0x001f_ffff;
        assert!(same_client(0x0020_0007, 0x0020_0002, MASK));
        assert!(!same_client(0x0080_0000, 0x0020_0002, MASK));
        // Sem saber quem é o gerenciador, a cópia conta como sendo do jogo: melhor o popup do que nada.
        assert!(!same_client(0x0080_0000, 0, MASK));
        assert!(!same_client(0, 0x0020_0002, MASK));
    }
}
