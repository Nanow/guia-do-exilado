//! Acompanha o `Client.txt` que o jogo grava no disco — o "tail" do app em Electron.
//!
//! Porte de `electron/log-watcher.cjs`: os mesmos quatro padrões de linha, a mesma leitura dos
//! últimos 3 MiB ao abrir (para recuperar área e nível), a mesma checagem a cada 500 ms, o mesmo
//! cuidado com arquivo recriado e a mesma correção dos IDs de área bugados do PoE 2.
//!
//! **Só lê o arquivo de log**, que é prática aceita pela GGG. Nada é escrito, nada é injetado e o
//! processo do jogo não é tocado.
//!
//! Os quatro padrões foram conferidos contra o log de uma sessão real em Linux:
//! casam sem alteração nenhuma. O único cuidado novo é o fim de linha CRLF.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;

/// De quanto em quanto tempo o app confere o arquivo (igual ao `POLL_MS` de hoje).
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Quanto se lê do fim do arquivo ao começar, para saber onde o personagem está.
const BACKSCAN_BYTES: u64 = 3 * 1024 * 1024;

/// Por que a leitura não está funcionando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogError {
    /// Nenhum `Client.txt` foi encontrado (nem escolhido nas Configurações).
    NotFound,
    /// O arquivo existe mas não deu para ler (permissão, disco).
    Io(String),
}

/// O que uma linha do log quis dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEventKind {
    /// O jogo gerou uma área: é como o app sabe onde o personagem está.
    Area { area_id: String, area_level: i64, seed: Option<String> },
    /// Subiu de nível.
    Level { character: String, class_name: String, level: i64 },
    /// Morreu (abatido ou suicídio, como no app em Electron).
    Death { character: String },
    /// Entrou na tela de login/seleção de personagem, ou o log acabou de abrir.
    Login,
    /// Estado da leitura (não vem de linha do log).
    Status { file: Option<PathBuf>, ok: bool, error: Option<LogError> },
}

/// Um evento com o carimbo do log e a marca de "veio do histórico".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEvent {
    pub kind: LogEventKind,
    /// `2026/11/14 21:03:11`, como está no log. `None` quando a linha não traz carimbo.
    pub time: Option<String>,
    /// `true` = recuperado da leitura inicial do arquivo, não aconteceu agora.
    pub initial: bool,
}

impl LogEvent {
    fn now(kind: LogEventKind, time: Option<String>) -> Self {
        Self { kind, time, initial: false }
    }

    fn into_history(mut self) -> Self {
        self.initial = true;
        self
    }

    /// Nome do personagem, quando o evento tem um.
    pub fn character(&self) -> Option<&str> {
        match &self.kind {
            LogEventKind::Level { character, .. } | LogEventKind::Death { character } => Some(character),
            _ => None,
        }
    }
}

fn re_area() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"Generating level (\d+) area "([^"]+)"(?: with seed (\d+))?"#).expect("padrão fixo"))
}

fn re_level() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\] : (.+?) \(([^)]+)\) is now level (\d+)").expect("padrão fixo"))
}

fn re_death() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\] : (.+?) (?:has been slain|has committed suicide).?$").expect("padrão fixo"))
}

fn re_login() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)connected to [^ ]*\.login\.|\*{5} LOG FILE OPENING").expect("padrão fixo"))
}

fn re_time() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(\d{4}/\d{2}/\d{2} \d{2}:\d{2}:\d{2})").expect("padrão fixo"))
}

/// Corrige o id da área como o app em Electron (e o Exile-UI) faz.
///
/// Dois ids vêm com um `_` sobrando no fim, erro do próprio jogo; e algumas áreas aparecem com
/// `c_` na frente, que os dados não usam. O `c_` só sai quando o que vem depois é `g` ou `p`
/// seguido de dígito — no app em Electron isso é um olhar-adiante `(?=(g|p)\d)`, que a biblioteca de
/// regex do Rust não tem, então a borda é conferida à mão.
fn fix_area_id(raw: &str) -> String {
    let id = match raw.to_lowercase().as_str() {
        "c_g2_9_2_" => "c_g2_9_2".to_string(),
        "c_g3_16_" => "c_g3_16".to_string(),
        outro => outro.to_string(),
    };
    let Some(resto) = id.strip_prefix("c_") else { return id };
    let mut letras = resto.chars();
    match (letras.next(), letras.next()) {
        (Some('g' | 'p'), Some(digito)) if digito.is_ascii_digit() => resto.to_string(),
        _ => id,
    }
}

/// Interpreta uma linha do log. `None` quando a linha não interessa — e a esmagadora maioria não.
pub fn parse_line(line: &str) -> Option<LogEvent> {
    // CRLF: o log em Linux também é CRLF (medido). Sem isto o `$` do padrão de morte nunca casa.
    let line = line.trim_end_matches(['\r', '\n']);
    let time = re_time().captures(line).map(|c| c[1].to_string());

    if let Some(c) = re_area().captures(line) {
        return Some(LogEvent::now(
            LogEventKind::Area {
                area_id: fix_area_id(&c[2]),
                area_level: c[1].parse().unwrap_or(0),
                seed: c.get(3).map(|m| m.as_str().to_string()),
            },
            time,
        ));
    }
    if let Some(c) = re_level().captures(line) {
        return Some(LogEvent::now(
            LogEventKind::Level {
                character: c[1].trim().to_string(),
                class_name: c[2].trim().to_string(),
                level: c[3].parse().unwrap_or(0),
            },
            time,
        ));
    }
    if let Some(c) = re_death().captures(line) {
        return Some(LogEvent::now(LogEventKind::Death { character: c[1].trim().to_string() }, time));
    }
    if re_login().is_match(line) {
        return Some(LogEvent::now(LogEventKind::Login, time));
    }
    None
}

/// Lê o fim do `Client.txt` e, depois, só o que foi acrescentado.
///
/// Não tem thread própria de propósito: quem chama decide o ritmo (`POLL_INTERVAL`), e assim o
/// comportamento inteiro é testável com `cargo test`.
#[derive(Debug, Default)]
pub struct LogWatcher {
    file: Option<PathBuf>,
    offset: u64,
    /// Linha cortada no meio pela última leitura.
    partial: String,
    /// Personagem do jogador, em minúsculas (Configurações → `log.character`).
    character: String,
}

impl LogWatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Qual arquivo está sendo lido.
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn set_character(&mut self, name: &str) {
        self.character = name.trim().to_lowercase();
    }

    /// Começa (ou recomeça) a ler um arquivo. Devolve o que o histórico contou, e por último o
    /// estado da leitura — mesma ordem do app em Electron.
    pub fn start(&mut self, file: Option<PathBuf>) -> Vec<LogEvent> {
        self.partial.clear();
        self.offset = 0;
        self.file = file;
        let Some(caminho) = self.file.clone() else {
            return vec![LogEvent::now(
                LogEventKind::Status { file: None, ok: false, error: Some(LogError::NotFound) },
                None,
            )];
        };

        let mut eventos = match std::fs::metadata(&caminho) {
            Ok(meta) => {
                let tamanho = meta.len();
                let historico = self.backscan(&caminho, tamanho);
                self.offset = tamanho;
                historico
            }
            Err(err) => {
                return vec![LogEvent::now(
                    LogEventKind::Status {
                        file: Some(caminho),
                        ok: false,
                        error: Some(LogError::Io(err.to_string())),
                    },
                    None,
                )]
            }
        };
        eventos.push(LogEvent::now(
            LogEventKind::Status { file: Some(caminho), ok: true, error: None },
            None,
        ));
        eventos
    }

    /// Lê o final do arquivo para recuperar a área e o nível atuais.
    fn backscan(&self, caminho: &Path, tamanho: u64) -> Vec<LogEvent> {
        let inicio = tamanho.saturating_sub(BACKSCAN_BYTES);
        if tamanho == inicio {
            return Vec::new();
        }
        let Ok(mut arquivo) = File::open(caminho) else { return Vec::new() };
        if arquivo.seek(SeekFrom::Start(inicio)).is_err() {
            return Vec::new();
        }
        let mut bruto = Vec::new();
        if arquivo.take(tamanho - inicio).read_to_end(&mut bruto).is_err() {
            return Vec::new();
        }
        // O log é ASCII, mas um corte no meio de um caractere não pode derrubar a leitura.
        let texto = String::from_utf8_lossy(&bruto);
        let mut linhas: Vec<&str> = texto.split('\n').collect();
        if inicio > 0 && !linhas.is_empty() {
            // A primeira linha começou antes do corte: estaria pela metade.
            linhas.remove(0);
        }

        let mut ultima_area = None;
        let mut ultimo_nivel = None;
        let mut login_depois_da_area = false;
        for linha in linhas {
            let Some(evento) = parse_line(linha) else { continue };
            match &evento.kind {
                LogEventKind::Area { .. } => {
                    ultima_area = Some(evento);
                    login_depois_da_area = false;
                }
                LogEventKind::Login => login_depois_da_area = true,
                LogEventKind::Level { .. } if self.is_mine(&evento) => ultimo_nivel = Some(evento),
                _ => {}
            }
        }

        let mut saida = Vec::new();
        if let Some(evento) = ultimo_nivel {
            saida.push(evento.into_history());
        }
        if let Some(evento) = ultima_area {
            saida.push(evento.into_history());
        }
        // Último evento foi login sem área depois: o jogador está na tela de seleção.
        if login_depois_da_area {
            saida.push(LogEvent::now(LogEventKind::Login, None).into_history());
        }
        saida
    }

    /// Lê o que o jogo acrescentou desde a última vez.
    pub fn poll(&mut self) -> Vec<LogEvent> {
        let Some(caminho) = self.file.clone() else { return Vec::new() };
        let Ok(meta) = std::fs::metadata(&caminho) else {
            // O arquivo sumiu por um instante (o jogo recriando o log): tenta de novo depois.
            return Vec::new();
        };
        let tamanho = meta.len();
        if tamanho < self.offset {
            // Arquivo recriado ou cortado (`LatestClient.txt` numa sessão nova).
            self.offset = 0;
            self.partial.clear();
        }
        if tamanho == self.offset {
            return Vec::new();
        }

        let pedaco = match ler_trecho(&caminho, self.offset, tamanho - self.offset) {
            Ok(pedaco) => pedaco,
            Err(err) => {
                return vec![LogEvent::now(
                    LogEventKind::Status {
                        file: Some(caminho),
                        ok: false,
                        error: Some(LogError::Io(err.to_string())),
                    },
                    None,
                )]
            }
        };
        self.offset = tamanho;

        let texto = format!("{}{}", self.partial, String::from_utf8_lossy(&pedaco));
        let mut linhas: Vec<&str> = texto.split('\n').collect();
        // A última parte não tem fim de linha: pode ser uma linha ainda sendo escrita.
        self.partial = linhas.pop().unwrap_or("").to_string();

        linhas
            .into_iter()
            .filter_map(parse_line)
            .filter(|evento| self.is_mine(evento))
            .collect()
    }

    /// O evento é do personagem do jogador? Sem personagem configurado, tudo passa — quem decide
    /// quem é o "nosso" personagem é o `log_state`, como no app em Electron.
    fn is_mine(&self, evento: &LogEvent) -> bool {
        match evento.character() {
            Some(nome) if !self.character.is_empty() => nome.to_lowercase() == self.character,
            _ => true,
        }
    }
}

fn ler_trecho(caminho: &Path, de: u64, quanto: u64) -> std::io::Result<Vec<u8>> {
    let mut arquivo = File::open(caminho)?;
    arquivo.seek(SeekFrom::Start(de))?;
    let mut buffer = Vec::new();
    arquivo.take(quanto).read_to_end(&mut buffer)?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Linhas copiadas do `Client.txt` real desta máquina (o nome do jogador trocado).
    const AREA: &str = "2026/11/14 21:03:11 1234567 cffb0c15 [DEBUG Client 316] Generating level 79 area \"MapWaywardIsle\" with seed 1298744249\r";
    const NIVEL: &str = "2026/11/14 21:10:00 1234567 cffb0c15 [INFO Client 316] : Exilado (Infernalist) is now level 94\r";
    const MORTE: &str = "2026/11/14 21:11:00 1234567 cffb0c15 [INFO Client 316] : Exilado has been slain.\r";
    const LOGIN: &str = "2026/11/14 20:59:00 1234567 cffb0c15 [INFO Client 316] Connected to sao.login.pathofexile2.com in 13ms.\r";

    fn arquivo_de_teste(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-teste-log-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("Client.txt")
    }

    #[test]
    fn le_as_quatro_linhas_do_log_real() {
        assert_eq!(
            parse_line(AREA).unwrap().kind,
            LogEventKind::Area {
                area_id: "mapwaywardisle".into(),
                area_level: 79,
                seed: Some("1298744249".into()),
            }
        );
        assert_eq!(parse_line(AREA).unwrap().time.as_deref(), Some("2026/11/14 21:03:11"));
        assert_eq!(
            parse_line(NIVEL).unwrap().kind,
            LogEventKind::Level {
                character: "Exilado".into(),
                class_name: "Infernalist".into(),
                level: 94,
            }
        );
        assert_eq!(parse_line(MORTE).unwrap().kind, LogEventKind::Death { character: "Exilado".into() });
        assert_eq!(parse_line(LOGIN).unwrap().kind, LogEventKind::Login);
        assert_eq!(parse_line("2026/11/14 20:58:00 ***** LOG FILE OPENING *****").unwrap().kind, LogEventKind::Login);
    }

    #[test]
    fn linha_comum_do_log_nao_vira_evento() {
        assert!(parse_line("").is_none());
        assert!(parse_line("2026/11/14 21:03:11 1234 [INFO Client 316] Async connecting to 1.2.3.4").is_none());
        assert!(parse_line("Generating level area \"SemNivel\"").is_none());
    }

    #[test]
    fn area_sem_semente_e_aceita() {
        let evento = parse_line("[DEBUG Client 316] Generating level 1 area \"G1_1\"").unwrap();
        assert_eq!(
            evento.kind,
            LogEventKind::Area { area_id: "g1_1".into(), area_level: 1, seed: None }
        );
    }

    #[test]
    fn corrige_os_ids_bugados_e_o_prefixo_c() {
        // Os dois ids com `_` sobrando, como no app em Electron. As duas correções se somam: primeiro
        // cai o `_` do fim, depois o `c_` do começo — e o que sobra é o id que `assets/data/`
        // usa de verdade (`g2_9_2`, `g3_16`).
        assert_eq!(fix_area_id("C_G2_9_2_"), "g2_9_2");
        assert_eq!(fix_area_id("c_g3_16_"), "g3_16");
        // `c_` sai quando vem `g`/`p` + dígito...
        assert_eq!(fix_area_id("C_G1_2"), "g1_2");
        assert_eq!(fix_area_id("c_p3_4"), "p3_4");
        // ...e fica quando não vem (a borda que o olhar-adiante do TypeScript garantia).
        assert_eq!(fix_area_id("c_town"), "c_town");
        assert_eq!(fix_area_id("c_gx_1"), "c_gx_1");
    }

    #[test]
    fn a_morte_por_suicidio_tambem_conta() {
        let evento = parse_line("[INFO Client 316] : Exilado has committed suicide.").unwrap();
        assert_eq!(evento.kind, LogEventKind::Death { character: "Exilado".into() });
    }

    #[test]
    fn sem_arquivo_o_estado_e_nao_encontrado() {
        let mut watcher = LogWatcher::new();
        let eventos = watcher.start(None);
        assert_eq!(
            eventos[0].kind,
            LogEventKind::Status { file: None, ok: false, error: Some(LogError::NotFound) }
        );
    }

    #[test]
    fn arquivo_que_nao_existe_vira_erro_de_leitura() {
        let mut watcher = LogWatcher::new();
        let caminho = PathBuf::from("/nao/existe/Client.txt");
        let eventos = watcher.start(Some(caminho.clone()));
        match &eventos[0].kind {
            LogEventKind::Status { ok: false, error: Some(LogError::Io(_)), file } => {
                assert_eq!(file.as_deref(), Some(caminho.as_path()));
            }
            outro => panic!("esperava erro de leitura, veio {outro:?}"),
        }
    }

    #[test]
    fn o_historico_devolve_o_nivel_e_a_area_atuais() {
        let caminho = arquivo_de_teste("historico");
        let mut arquivo = File::create(&caminho).unwrap();
        for linha in [LOGIN, NIVEL, AREA] {
            writeln!(arquivo, "{linha}").unwrap();
        }
        drop(arquivo);

        let mut watcher = LogWatcher::new();
        let eventos = watcher.start(Some(caminho.clone()));
        assert!(eventos.iter().take(2).all(|e| e.initial), "o histórico vem marcado: {eventos:?}");
        assert!(matches!(eventos[0].kind, LogEventKind::Level { level: 94, .. }));
        assert!(matches!(eventos[1].kind, LogEventKind::Area { area_level: 79, .. }));
        assert!(matches!(eventos[2].kind, LogEventKind::Status { ok: true, .. }));
        // Nada novo foi escrito: a checagem não devolve nada.
        assert!(watcher.poll().is_empty());
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn login_depois_da_ultima_area_significa_tela_de_selecao() {
        let caminho = arquivo_de_teste("selecao");
        let mut arquivo = File::create(&caminho).unwrap();
        for linha in [AREA, LOGIN] {
            writeln!(arquivo, "{linha}").unwrap();
        }
        drop(arquivo);

        let mut watcher = LogWatcher::new();
        let eventos = watcher.start(Some(caminho.clone()));
        assert!(
            eventos.iter().any(|e| e.kind == LogEventKind::Login && e.initial),
            "{eventos:?}"
        );
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn so_le_o_que_o_jogo_acrescentou() {
        let caminho = arquivo_de_teste("tail");
        std::fs::write(&caminho, format!("{AREA}\r\n")).unwrap();

        let mut watcher = LogWatcher::new();
        watcher.start(Some(caminho.clone()));

        let mut arquivo = std::fs::OpenOptions::new().append(true).open(&caminho).unwrap();
        write!(arquivo, "{NIVEL}\r\n{MORTE}\r\n").unwrap();
        drop(arquivo);

        let eventos = watcher.poll();
        assert_eq!(eventos.len(), 2, "{eventos:?}");
        assert!(eventos.iter().all(|e| !e.initial), "ao vivo não é histórico");
        assert!(matches!(eventos[0].kind, LogEventKind::Level { level: 94, .. }));
        assert!(matches!(eventos[1].kind, LogEventKind::Death { .. }));
        assert!(watcher.poll().is_empty(), "sem novidade, nada de novo");
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn linha_escrita_pela_metade_espera_o_resto() {
        let caminho = arquivo_de_teste("metade");
        std::fs::write(&caminho, b"").unwrap();
        let mut watcher = LogWatcher::new();
        watcher.start(Some(caminho.clone()));

        let (comeco, fim) = NIVEL.split_at(40);
        std::fs::write(&caminho, comeco).unwrap();
        assert!(watcher.poll().is_empty(), "linha incompleta não vira evento");
        std::fs::write(&caminho, format!("{comeco}{fim}\r\n")).unwrap();
        let eventos = watcher.poll();
        assert_eq!(eventos.len(), 1, "{eventos:?}");
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn arquivo_recriado_volta_a_ser_lido_do_comeco() {
        let caminho = arquivo_de_teste("recriado");
        std::fs::write(&caminho, format!("{AREA}\r\n{NIVEL}\r\n")).unwrap();
        let mut watcher = LogWatcher::new();
        watcher.start(Some(caminho.clone()));

        // Nova sessão do jogo: o log encolheu.
        std::fs::write(&caminho, format!("{LOGIN}\r\n")).unwrap();
        let eventos = watcher.poll();
        assert_eq!(eventos.len(), 1, "{eventos:?}");
        assert_eq!(eventos[0].kind, LogEventKind::Login);
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn com_personagem_configurado_o_grupo_e_ignorado() {
        let caminho = arquivo_de_teste("grupo");
        std::fs::write(&caminho, b"").unwrap();
        let mut watcher = LogWatcher::new();
        watcher.set_character("Exilado");
        watcher.start(Some(caminho.clone()));

        let outro = "2026/11/14 21:12:00 1 a [INFO Client 316] : Companheiro (Witch) is now level 30\r";
        std::fs::write(&caminho, format!("{outro}\r\n{NIVEL}\r\n")).unwrap();
        let eventos = watcher.poll();
        assert_eq!(eventos.len(), 1, "só o nosso personagem: {eventos:?}");
        assert_eq!(eventos[0].character(), Some("Exilado"));
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }
}
