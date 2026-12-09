//! O caminho inteiro da camada Linux: linha do `Client.txt` → `gde-platform` → regras do `gde-core`.
//!
//! É o teste que prova que as duas metades se encaixam: o observador do log produz exatamente os
//! eventos que o núcleo já esperava (`guide_engine::on_area/on_login/on_death`,
//! `maps::MapTracker::on_area`, `timer::Timer::on_area`), sem adaptador no meio.
//!
//! Nada aqui abre janela, lê teclado ou precisa do jogo rodando.

use std::fs;
use std::path::PathBuf;

use gde_core::config::{self, GameNames};
use gde_core::guide_engine::GuideEngine;
use gde_core::maps::MapTracker;
use gde_core::timer::{NewRun, Timer, TimerEvent};
use gde_core::{GameData, UiLang};
use gde_platform::{LogState, LogStatus, LogWatcher, Signal};

/// Uma linha de log no formato que o jogo escreve (ASCII, CRLF).
fn linha(texto: &str) -> String {
    format!("2026/11/30 21:00:00 11596200 81f504ef {texto}\r\n")
}

fn client_txt(nome: &str, linhas: &[String]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gde-teste-nucleo-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("pasta de teste");
    let arquivo = dir.join("Client.txt");
    fs::write(&arquivo, linhas.concat()).expect("Client.txt de teste");
    arquivo
}

/// Tudo o que o app guarda enquanto joga, do lado do núcleo.
struct Nucleo {
    data: GameData,
    guide: GuideEngine,
    maps: MapTracker,
    timer: Timer,
    cfg: config::AppConfig,
    eventos_do_cronometro: Vec<TimerEvent>,
}

impl Nucleo {
    fn novo() -> Self {
        Self {
            data: GameData::load().expect("os dados embutidos têm de carregar"),
            guide: GuideEngine::default(),
            maps: MapTracker::from_runs(Vec::new()),
            timer: Timer::default(),
            cfg: config::AppConfig::default(),
            eventos_do_cronometro: Vec::new(),
        }
    }

    /// O repasse que a interface vai fazer nas fases seguintes, escrito uma vez aqui.
    fn aplicar(&mut self, sinal: &Signal, agora: i64) {
        match sinal {
            Signal::Area { area_id, area_level, seed, initial } => {
                let view = self.data.view(UiLang::PtBr, GameNames::En);
                self.guide.on_area(area_id, *initial, view, &self.cfg.guide, agora);
                self.maps.on_area(area_id, *area_level, seed.as_deref(), agora, &self.data.atlas_maps);
                if !*initial {
                    let novo = NewRun { id: "teste".into(), started_at: "2026-11-30T21:00:00.000Z".into(), now_ms: agora, ..NewRun::default() };
                    let evento = self.timer.on_area(area_id, &self.cfg.timer, &self.data, novo);
                    self.eventos_do_cronometro.push(evento);
                }
            }
            Signal::Login => self.guide.on_login(),
            Signal::Death => self.guide.on_death(agora),
            Signal::LevelUp { .. } | Signal::StatusChanged => {}
        }
    }

    fn passo_atual(&self) -> Option<String> {
        let view = self.data.view(UiLang::PtBr, GameNames::En);
        let pages = self.guide.pages(view, &self.cfg.guide);
        pages.current().map(|passo| passo.step.id.clone())
    }

    fn ato_atual(&self) -> u32 {
        let view = self.data.view(UiLang::PtBr, GameNames::En);
        self.guide.pages(view, &self.cfg.guide).current_act()
    }
}

#[test]
fn a_campanha_anda_conforme_o_log_do_jogo() {
    let arquivo = client_txt(
        "campanha",
        &[
            linha("***** LOG FILE OPENING *****"),
            linha("[INFO Client 316] : Exilado (Infernalist) is now level 2"),
            linha("[DEBUG Client 316] Generating level 1 area \"g1_1\" with seed 1"),
        ],
    );

    let mut watcher = LogWatcher::new();
    let mut estado = LogState::new();
    let mut nucleo = Nucleo::novo();
    let mut agora = 1_000i64;

    // Abertura: o histórico diz onde o personagem está.
    for evento in watcher.start(Some(arquivo.clone())) {
        if let Some(sinal) = estado.handle(&evento, "") {
            nucleo.aplicar(&sinal, agora);
        }
    }
    assert_eq!(estado.status, LogStatus::Ok, "o arquivo foi lido");
    assert_eq!(estado.character, "Exilado");
    assert_eq!(estado.level, Some(2));
    assert_eq!(estado.area_id.as_deref(), Some("g1_1"));
    assert_eq!(nucleo.passo_atual().as_deref(), Some("a1-01"), "o guia abriu no passo da 1ª área");
    assert!(
        nucleo.eventos_do_cronometro.is_empty(),
        "área lida do histórico não começa campanha nova"
    );

    // Agora o jogo avança de verdade.
    let acrescentar = |texto: &str| {
        let mut texto_atual = fs::read_to_string(&arquivo).unwrap();
        texto_atual.push_str(&linha(texto));
        fs::write(&arquivo, texto_atual).unwrap();
    };

    acrescentar("[DEBUG Client 316] Generating level 1 area \"g1_town\" with seed 2");
    agora += 60_000;
    for evento in watcher.poll() {
        if let Some(sinal) = estado.handle(&evento, "") {
            nucleo.aplicar(&sinal, agora);
        }
    }
    assert_eq!(estado.area_id.as_deref(), Some("g1_town"));
    assert_eq!(nucleo.passo_atual().as_deref(), Some("a1-02"), "entrou na cidade: o guia andou");
    assert_eq!(nucleo.ato_atual(), 1);

    // Subir de nível e morrer são eventos que o guia usa.
    acrescentar("[INFO Client 316] : Exilado (Infernalist) is now level 5");
    acrescentar("[INFO Client 316] : Exilado has been slain.");
    agora += 60_000;
    let mut subiu = false;
    let mut morreu = false;
    for evento in watcher.poll() {
        if let Some(sinal) = estado.handle(&evento, "") {
            subiu |= matches!(sinal, Signal::LevelUp { level: 5, .. });
            morreu |= matches!(sinal, Signal::Death);
            nucleo.aplicar(&sinal, agora);
        }
    }
    assert!(subiu, "a subida de nível chegou ao app");
    assert!(morreu, "a morte chegou ao app");
    assert_eq!(estado.level, Some(5));

    // Renascimento: voltar à cidade depois de morrer não é avanço na rota.
    acrescentar("[DEBUG Client 316] Generating level 1 area \"g1_town\" with seed 2");
    agora += 1_000;
    for evento in watcher.poll() {
        if let Some(sinal) = estado.handle(&evento, "") {
            nucleo.aplicar(&sinal, agora);
        }
    }
    assert_eq!(nucleo.passo_atual().as_deref(), Some("a1-02"), "o renascimento não empurra a rota");

    let _ = fs::remove_dir_all(arquivo.parent().unwrap());
}

#[test]
fn a_primeira_area_comeca_o_cronometro_e_o_login_pausa() {
    let arquivo = client_txt("cronometro", &[linha("***** LOG FILE OPENING *****")]);
    let mut watcher = LogWatcher::new();
    let mut estado = LogState::new();
    let mut nucleo = Nucleo::novo();

    for evento in watcher.start(Some(arquivo.clone())) {
        if let Some(sinal) = estado.handle(&evento, "") {
            nucleo.aplicar(&sinal, 0);
        }
    }
    assert!(estado.on_login_screen, "o log acabou de abrir: tela de login");

    let mut texto = fs::read_to_string(&arquivo).unwrap();
    texto.push_str(&linha("[DEBUG Client 316] Generating level 1 area \"g1_1\" with seed 7"));
    fs::write(&arquivo, texto).unwrap();

    for evento in watcher.poll() {
        if let Some(sinal) = estado.handle(&evento, "") {
            nucleo.aplicar(&sinal, 1_000);
        }
    }
    assert!(!estado.on_login_screen, "entrar numa área tira da tela de login");
    assert_eq!(
        nucleo.eventos_do_cronometro,
        vec![TimerEvent::Started],
        "entrar na 1ª área com início automático começa a campanha"
    );

    // O ambiente que o cronômetro consome sai do log + do foco, sem adaptador.
    let foco = gde_platform::Foreground {
        available: true,
        poe_focused: false,
        ..gde_platform::Foreground::default()
    };
    let env = estado.timer_env(&foco, 0.0);
    assert_eq!(
        nucleo.timer.pause_reason(&nucleo.cfg.timer, &env, &nucleo.data),
        gde_core::timer::TimerReason::Focus,
        "jogo fora de foco pausa, como nas Configurações"
    );

    let _ = fs::remove_dir_all(arquivo.parent().unwrap());
}

#[test]
fn um_mapa_do_atlas_entra_no_contador_de_passadas() {
    // `MapWaywardIsle` é uma das 1.432 linhas de área do log real desta máquina.
    let arquivo = client_txt(
        "mapa",
        &[linha("[DEBUG Client 316] Generating level 79 area \"MapWaywardIsle\" with seed 1298744249")],
    );
    let mut watcher = LogWatcher::new();
    let mut estado = LogState::new();
    let mut nucleo = Nucleo::novo();

    for evento in watcher.start(Some(arquivo.clone())) {
        if let Some(sinal) = estado.handle(&evento, "") {
            // Histórico: `initial = true`, e o contador de mapas usa isso igual ao app em Electron.
            nucleo.aplicar(&sinal, 5_000);
        }
    }
    assert_eq!(estado.area_id.as_deref(), Some("mapwaywardisle"));
    assert_eq!(estado.area_level, Some(79));
    assert!(
        nucleo.maps.current.is_some(),
        "o id do log tem de casar com um mapa de `atlas-maps.json`"
    );
    assert_eq!(nucleo.maps.runs.len(), 1, "uma passada aberta");

    let _ = fs::remove_dir_all(arquivo.parent().unwrap());
}

/// Lê o `Client.txt` **de verdade** desta máquina, quando ele existe.
///
/// Não falha onde o jogo não está instalado (CI, outra máquina): o que se confere é que o arquivo
/// que o jogo escreve de fato produz os eventos que o núcleo consome.
#[test]
fn o_client_txt_de_verdade_alimenta_o_nucleo() {
    let Some(arquivo) = gde_platform::poe_paths::find_client_logs().into_iter().next() else {
        return;
    };
    let mut watcher = LogWatcher::new();
    let mut estado = LogState::new();
    let mut nucleo = Nucleo::novo();
    let mut areas = 0;

    for evento in watcher.start(Some(arquivo.file.clone())) {
        if let Some(sinal) = estado.handle(&evento, "") {
            if matches!(sinal, Signal::Area { .. }) {
                areas += 1;
            }
            nucleo.aplicar(&sinal, 10_000);
        }
    }

    assert_eq!(estado.status, LogStatus::Ok, "o log de verdade tem de ser legível");
    assert!(arquivo.size > 0);
    if areas > 0 {
        // Veio área do histórico: então o núcleo sabe onde o personagem estava.
        assert!(estado.area_id.is_some());
        assert!(estado.area_level.is_some());
    }
}
