//! Se uma janela é o Path of Exile 2: a regra, sem sistema operacional nenhum.
//!
//! Porte do `matchGame()` e do `matchByExe()` do `electron/win32.cjs` (a 0.6.0, commit `5968c5e`). A cascata do Windows
//! é **idêntica** à de lá, inclusive em ignorar título de navegador e título longo. O Linux acrescenta duas regras dele:
//! a classe do Steam sob Proton, na frente, e a do cliente da GGG sob Wine, no fim.
//!
//! Quem lê a classe, o título e o executável da janela é a camada de cada sistema (`linux::focus`, e a do Windows quando
//! ela entrar); aqui só se decide. Assim a regra dos dois sistemas é conferida no Linux, com `cargo test`.

use std::sync::OnceLock;

use regex::Regex;

use crate::platform::Strategy;

/// Em qual sistema a janela foi lida. Muda quais regras entram na cascata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Linux,
    Windows,
}

/// Classe da janela do jogo no Windows (o `FindWindowW("POEWindowClass")` da 0.6.0). Comparada como lá: exata.
pub const WINDOWS_CLASS: &str = "POEWindowClass";

/// Classe X11 da janela do jogo sob Proton: `steam_app_<appid>`, medido com o jogo rodando.
const STEAM_CLASS: &str = "steam_app_2694490";

/// Título da janela do jogo.
const GAME_TITLE: &str = "path of exile 2";

/// Título do PoE 1, que **não** é o jogo deste app.
const POE1_TITLE: &str = "path of exile";

/// O título da regra "só título" tem no máximo isto, contado como o `title.length` do JavaScript (unidades UTF-16).
const TITLE_MAX: usize = 60;

/// Aba de navegador ou vídeo com o nome do jogo no título não é o jogo. Mesma lista da 0.6.0.
fn re_browser() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(google chrome|microsoft.{0,2}edge|mozilla firefox|brave|opera|vivaldi|chromium|\barc\b|youtube|twitch|discord|reddit|\bpáginas?\b|\bpages?\b)",
        )
        .expect("padrão fixo")
    })
}

/// O título começa com "Path of Exile 2" e a palavra acaba ali (`/^path of exile 2\b/i`). O `\b` é o do JavaScript,
/// que só conhece ASCII: "Path of Exile 2023" não passa, "Path of Exile 2 — GeForce NOW" passa.
fn re_title() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^path of exile 2(?-u:\b)").expect("padrão fixo"))
}

/// Nomes de executável do cliente (Standalone, Steam, Epic; a lista do PoE Overlay, a mesma da 0.6.0).
fn re_poe_exe() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^pathofexile(_x64)?(steam|egs)?(_kg)?\.exe$").expect("padrão fixo"))
}

/// Reconhece a janela do jogo, da regra mais exata para a mais tolerante.
#[derive(Debug, Clone)]
pub struct GameMatcher {
    host: Host,
    /// Texto que o jogador escolheu nas Configurações (`window.gameTitle`), em minúsculas.
    extra_title: String,
}

impl GameMatcher {
    pub fn new(host: Host) -> Self {
        Self { host, extra_title: String::new() }
    }

    pub fn set_extra_title(&mut self, text: &str) {
        self.extra_title = text.trim().to_lowercase();
    }

    /// Qual regra reconheceu o jogo nesta janela.
    pub fn match_game(&self, class: &str, title: &str) -> Strategy {
        let aparado = title.trim();
        let minusculo = aparado.to_lowercase();
        let navegador = re_browser().is_match(title);

        // Linux: sob Proton a classe é a do Steam. Título traduzido ou vazio ainda é a janela do jogo.
        if self.host == Host::Linux && class.to_lowercase().contains(STEAM_CLASS) {
            return if minusculo == GAME_TITLE { Strategy::ClassAndTitle } else { Strategy::SteamClass };
        }

        // Daqui até a regra do Wine, a cascata da 0.6.0, igual.
        let classe_do_jogo = class == WINDOWS_CLASS;
        if classe_do_jogo && title.to_lowercase().contains(GAME_TITLE) {
            return Strategy::ClassAndTitle;
        }
        // Título escolhido pelo jogador (Configurações): vale em qualquer classe, menos num navegador.
        if !self.extra_title.is_empty() && title.to_lowercase().contains(&self.extra_title) && !navegador {
            return Strategy::PlayerTitle;
        }
        // Título do PoE 2 em outra classe (GeForce NOW, streaming, outro cliente). O título do jogo é curto e não tem
        // marca de navegador.
        if re_title().is_match(aparado) && title.encode_utf16().count() <= TITLE_MAX && !navegador {
            return Strategy::TitleOnly;
        }
        // Classe do jogo com título diferente do esperado (traduzido ou vazio). O PoE 1 se chama só "Path of Exile".
        if classe_do_jogo && minusculo != POE1_TITLE {
            return Strategy::ClassOnly;
        }

        // Linux: o cliente da GGG sob Wine tem o nome do executável como classe.
        let classe = class.to_lowercase();
        let classe_do_wine = classe.contains("pathofexile") || classe.contains("poewindowclass");
        if self.host == Host::Linux && classe_do_wine && minusculo != POE1_TITLE {
            return Strategy::ClassOnly;
        }
        Strategy::None
    }

    /// Último recurso: o executável dono da janela. `exe` é o caminho inteiro (Windows) ou só o nome (Linux, que não
    /// guarda o caminho: a linha de comando pode ter pasta pessoal dentro).
    ///
    /// O PoE 1 fica de fora pelo título "Path of Exile", a não ser que o caminho diga que é o PoE 2.
    pub fn match_exe(&self, exe: Option<&str>, title: &str) -> Strategy {
        let Some(exe) = exe else { return Strategy::None };
        let nome = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
        if !re_poe_exe().is_match(nome) {
            return Strategy::None;
        }
        if exe.to_lowercase().contains(GAME_TITLE) || title.to_lowercase().contains(GAME_TITLE) {
            return Strategy::Executable;
        }
        if title.trim().eq_ignore_ascii_case(POE1_TITLE) {
            return Strategy::None;
        }
        Strategy::Executable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linux() -> GameMatcher {
        GameMatcher::new(Host::Linux)
    }

    fn windows() -> GameMatcher {
        GameMatcher::new(Host::Windows)
    }

    // ───────────── Linux ─────────────

    #[test]
    fn reconhece_o_jogo_como_ele_aparece_nesta_maquina() {
        // Valores medidos com o PoE 2 aberto pelo Steam/Proton, na prova de conceito.
        assert_eq!(
            linux().match_game("steam_app_2694490 steam_app_2694490", "Path of Exile 2"),
            Strategy::ClassAndTitle
        );
    }

    #[test]
    fn classe_do_steam_com_titulo_estranho_ainda_e_o_jogo() {
        assert_eq!(linux().match_game("steam_app_2694490", ""), Strategy::SteamClass);
        assert_eq!(linux().match_game("steam_app_2694490", "Caminho do Exílio 2"), Strategy::SteamClass);
    }

    #[test]
    fn cliente_da_ggg_sob_wine_entra_pelo_titulo_ou_pela_classe() {
        assert_eq!(linux().match_game("pathofexile.exe", "Path of Exile 2"), Strategy::TitleOnly);
        assert_eq!(linux().match_game("pathofexile.exe", "qualquer coisa"), Strategy::ClassOnly);
        // PoE 1 não é este app.
        assert_eq!(linux().match_game("pathofexile.exe", "Path of Exile"), Strategy::None);
    }

    // ───────────── Windows (a cascata da 0.6.0) ─────────────

    #[test]
    fn no_windows_a_classe_e_o_titulo_reconhecem_o_jogo() {
        assert_eq!(windows().match_game("POEWindowClass", "Path of Exile 2"), Strategy::ClassAndTitle);
        // O `/path of exile 2/i` da 0.6.0 procura em qualquer lugar do título.
        assert_eq!(windows().match_game("POEWindowClass", "Path of Exile 2 (DX12)"), Strategy::ClassAndTitle);
    }

    #[test]
    fn no_windows_a_classe_do_jogo_com_titulo_traduzido_ou_vazio_ainda_e_o_jogo() {
        assert_eq!(windows().match_game("POEWindowClass", ""), Strategy::ClassOnly);
        assert_eq!(windows().match_game("POEWindowClass", "Caminho do Exílio 2"), Strategy::ClassOnly);
        // O PoE 1 tem a mesma classe e se chama só "Path of Exile".
        assert_eq!(windows().match_game("POEWindowClass", "Path of Exile"), Strategy::None);
        assert_eq!(windows().match_game("POEWindowClass", "  path of exile  "), Strategy::None);
    }

    #[test]
    fn no_windows_a_classe_e_comparada_exata_e_as_regras_do_linux_ficam_de_fora() {
        // A 0.6.0 compara a classe com `===`: outra grafia não é a classe do jogo.
        assert_eq!(windows().match_game("poewindowclass", "qualquer coisa"), Strategy::None);
        // A tolerância do Wine e a classe do Steam só existem no Linux.
        assert_eq!(linux().match_game("poewindowclass", "qualquer coisa"), Strategy::ClassOnly);
        assert_eq!(windows().match_game("pathofexile.exe", "qualquer coisa"), Strategy::None);
        assert_eq!(windows().match_game("steam_app_2694490", ""), Strategy::None);
    }

    #[test]
    fn no_windows_o_titulo_sozinho_vale_em_outra_classe() {
        // GeForce NOW, streaming, outro cliente: a classe não é a do jogo, o título curto é.
        assert_eq!(windows().match_game("OutraClasse", "Path of Exile 2"), Strategy::TitleOnly);
        assert_eq!(windows().match_game("OutraClasse", "Path of Exile 2 on GeForce NOW"), Strategy::TitleOnly);
    }

    // ───────────── os dois sistemas ─────────────

    #[test]
    fn aba_de_navegador_com_o_nome_do_jogo_nao_e_o_jogo() {
        for matcher in [linux(), windows()] {
            for (classe, titulo) in [
                ("firefox", "Path of Exile 2 1.0: tudo sobre - YouTube - Mozilla Firefox"),
                ("firefox", "Path of Exile 2 build guide - Google Chrome"),
                ("firefox", "Path of Exile 2 - Twitch"),
                // O exemplo do comentário da 0.6.0.
                ("Chrome_WidgetWin_1", "Path of Exile 2 1.0: notas - YouTube - Microsoft Edge"),
            ] {
                assert_eq!(matcher.match_game(classe, titulo), Strategy::None, "{titulo}");
            }
        }
    }

    #[test]
    fn titulo_longo_nao_passa_pela_regra_do_titulo() {
        let longo = format!("Path of Exile 2 {}", "x".repeat(60));
        for matcher in [linux(), windows()] {
            assert_eq!(matcher.match_game("sei-la", &longo), Strategy::None);
        }
    }

    /// Até 03/12/2026 o Linux aceitava qualquer título que **começasse** com "Path of Exile 2"; a 0.6.0 pede que a
    /// palavra acabe ali. Agora os dois seguem a 0.6.0.
    #[test]
    fn titulo_que_so_comeca_com_o_nome_do_jogo_nao_e_o_jogo() {
        for matcher in [linux(), windows()] {
            assert_eq!(matcher.match_game("sei-la", "Path of Exile 2023 — retrospectiva"), Strategy::None);
            assert_eq!(matcher.match_game("sei-la", "Path of Exile 2: notas"), Strategy::TitleOnly);
        }
    }

    #[test]
    fn o_titulo_escolhido_pelo_jogador_vale_em_qualquer_classe() {
        for host in [Host::Linux, Host::Windows] {
            let mut matcher = GameMatcher::new(host);
            matcher.set_extra_title("  GeForce NOW  ");
            assert_eq!(matcher.match_game("nvidia", "Jogando GeForce NOW"), Strategy::PlayerTitle);
            // Mas não numa aba de navegador.
            assert_eq!(matcher.match_game("firefox", "GeForce NOW - Google Chrome"), Strategy::None);
        }
    }

    #[test]
    fn janela_qualquer_nao_e_o_jogo() {
        for matcher in [linux(), windows()] {
            assert_eq!(matcher.match_game("code-oss", "projeto — Code"), Strategy::None);
            assert_eq!(matcher.match_game("", ""), Strategy::None);
        }
    }

    // ───────────── o executável ─────────────

    #[test]
    fn a_lista_de_executaveis_e_a_da_0_6_0() {
        for nome in ["PathOfExile.exe", "PathOfExileSteam.exe", "pathofexile_x64egs.exe", "PathOfExile_x64Steam.exe"] {
            assert!(re_poe_exe().is_match(nome), "{nome}");
        }
        for nome in ["Main", "steam.exe", "pathofexile"] {
            assert!(!re_poe_exe().is_match(nome), "{nome}");
        }
    }

    #[test]
    fn o_nome_do_executavel_e_o_ultimo_recurso() {
        // No Linux só o nome chega (o caminho fica no `/proc` e não sai de lá).
        assert_eq!(linux().match_exe(Some("PathOfExileSteam.exe"), "Path of Exile 2"), Strategy::Executable);
        assert_eq!(linux().match_exe(Some("PathOfExileSteam.exe"), ""), Strategy::Executable);
        assert_eq!(linux().match_exe(Some("PathOfExileSteam.exe"), "Path of Exile"), Strategy::None);
        assert_eq!(linux().match_exe(Some("Main"), "Path of Exile 2"), Strategy::None);
        assert_eq!(linux().match_exe(None, ""), Strategy::None);
    }

    #[test]
    fn no_windows_o_caminho_do_executavel_separa_o_poe_2_do_poe_1() {
        let poe2 = r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\PathOfExile.exe";
        let poe1 = r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile\PathOfExile.exe";
        // Com o título do PoE 1, quem decide é a pasta.
        assert_eq!(windows().match_exe(Some(poe2), "Path of Exile"), Strategy::Executable);
        assert_eq!(windows().match_exe(Some(poe1), "Path of Exile"), Strategy::None);
        // Título vazio ou traduzido: o nome do executável basta.
        assert_eq!(windows().match_exe(Some(poe1), ""), Strategy::Executable);
        let steam = r"D:\Jogos\PathOfExile_x64Steam.exe";
        assert_eq!(windows().match_exe(Some(steam), "Caminho do Exílio 2"), Strategy::Executable);
        assert_eq!(windows().match_exe(Some(r"C:\Windows\notepad.exe"), "Path of Exile 2"), Strategy::None);
    }
}
