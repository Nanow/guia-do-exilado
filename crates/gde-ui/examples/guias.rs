//! Desenha as abas Guias, Builds e Minha build em PNG, **sem abrir janela**, do tamanho que elas têm na janela do
//! app. Nenhum arquivo do jogador é lido nem gravado.
//!
//! ```bash
//! cargo run -p gde-ui --example guias -- /tmp/guias
//! ```

use std::path::{Path, PathBuf};

use iced::Size;

use gde_core::config::GameNames;
use gde_core::{Dictionary, GameData, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::{builds, guides, mine, pob};
use gde_ui::theme::{self as tk, Theme};

/// A build de exemplo das capturas da "Minha build".
const SAMPLE: &str = include_str!("dados/build-exemplo.xml");

/// Uma pasta com cara de PoB2 e três builds salvas, cada uma com a sua data.
fn fake_pob(program: &Path) -> PathBuf {
    let builds = program.join("userdata/Path of Building (PoE2)/Builds");
    std::fs::create_dir_all(&builds).expect("a pasta das builds");
    std::fs::write(program.join("Launch.lua"), "-- PoB2").expect("o Launch.lua");
    std::fs::write(program.join("manifest.xml"), "<PoBVersion><Version number=\"0.26.0\"/>").expect("a versão");
    for (name, hours) in [("Werewolf Oracle", 2_u64), ("Titan Boneshatter", 30), ("Spark Stormweaver v3", 200)] {
        let file = builds.join(format!("{name}.xml"));
        std::fs::write(&file, SAMPLE).expect("a build");
        let when = std::time::SystemTime::now() - std::time::Duration::from_secs(hours * 3600);
        std::fs::File::options().write(true).open(&file).and_then(|file| file.set_modified(when)).expect("a data da build");
    }
    program.to_path_buf()
}

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("guias"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados");
    // O que capturar: (nome, guia, capítulo). Sem guia, a biblioteca.
    let shots: &[(&str, Option<&str>, usize)] = &[
        ("biblioteca", None, 0),
        ("craft-0", Some("craft-basico"), 0),
        ("craft-1", Some("craft-basico"), 1),
        ("craft-2", Some("craft-basico"), 2),
        ("craft-3", Some("craft-basico"), 3),
        ("craft-4", Some("craft-basico"), 4),
        ("craft-5", Some("craft-basico"), 5),
        ("defesas-0", Some("defesas-resistencias"), 0),
        ("defesas-1", Some("defesas-resistencias"), 1),
        ("defesas-3", Some("defesas-resistencias"), 3),
        ("equip-1", Some("equipamentos-campanha"), 1),
        ("regex-1", Some("regex-no-poe2"), 1),
    ];
    let only = std::env::var("GDE_SHOT").ok();
    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("alta", 1320.0, 2600.0), ("menor", 1200.0, 583.0)] {
        for lang in UiLang::ALL {
            let config = gde_core::config::prepare(None, lang).config;
            // O português da interface com o jogo em português, e o inglês com o jogo em inglês; e um cruzado.
            for names in [GameNames::Pt, GameNames::En] {
                if (lang == UiLang::PtBr) != (names == GameNames::Pt) && size != "alta" {
                    continue;
                }
                let mut config = config.clone();
                config.ui.game_names = names;
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let theme = Theme::for_width(units.width).at(scale);
                let dict = Dictionary::new(lang).with_game(names);
                let tag = format!("{}-{}-{size}", lang.tag(), if names == GameNames::Pt { "jogo-pt" } else { "jogo-en" });
                for (name, guide, chapter) in shots {
                    if only.as_deref().is_some_and(|wanted| !name.starts_with(wanted)) {
                        continue;
                    }
                    let mut state = guides::State::default();
                    state.load_art_now();
                    state.demo_workshop();
                    if let Some(id) = guide {
                        state.update(guides::Message::Open(id), &mut config);
                        state.update(guides::Message::Chapter(*chapter), &mut config);
                    }
                    let scene = guides::Scene { theme, dict, pace: Pace::POSED, config: &config, view: data.view(lang, names) };
                    let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                    let file = dir.join(format!("guias-{name}-{tag}.png"));
                    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
                }
                // A "Minha build": uma build de exemplo, importada numa pasta de dados temporária.
                let desk_dir = std::env::temp_dir().join(format!("gde-capturas-minha-build-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&desk_dir);
                let mut desk = gde_ui::follow_desk::FollowDesk::open(&desk_dir, &gde_core::GameData::load().expect("os dados"));
                let source = gde_core::follow::Source { kind: gde_core::follow::SourceKind::Pobbin, url: "https://pobb.in/exemplo".into() };
                let followed = desk.import(SAMPLE, source, None, 0.0).expect("a build de exemplo entra");
                // A do planner do Maxroll não tem arquivo do PoB2: as contas pedem uma.
                let source = gde_core::follow::Source {
                    kind: gde_core::follow::SourceKind::Maxroll,
                    url: "https://maxroll.gg/poe2/planner/exemplo".into(),
                };
                let planner = desk.import(SAMPLE, source, None, 1.0).expect("a build de exemplo entra");
                if let Some(file) = desk.get(&planner).and_then(|build| desk.pob_file(build)) {
                    std::fs::remove_file(file).expect("o XML sai");
                }
                // O PoB2 de mentira, com três builds salvas; e nenhum.
                let mut pob = pob::State::default();
                pob.compare.scan(&fake_pob(&desk_dir.join("pob")).display().to_string());
                // As contas de uma build sem arquivo do PoB2: o jogador ainda não escolheu uma para elas.
                pob.set_basis(pob::compare::Basis::Picked, &config);
                let sem_pob = pob::State::default();
                let mut catalog = builds::State::default();
                catalog.load_art_now();
                // A aba Builds: a biblioteca, a página de uma build sem "Seguir" e a de uma com ele.
                let can_follow = gde_core::builds::Catalog::load()
                    .builds
                    .iter()
                    .find(|build| builds::follow_url(build).is_some())
                    .map(|build| build.id.clone())
                    .expect("uma build do catálogo que o Guia sabe seguir");
                for (name, open) in [("builds", None), ("build", Some("chaos-dot-lich")), ("build-seguir", Some(can_follow.as_str()))] {
                    if only.as_deref().is_some_and(|wanted| !name.starts_with(wanted)) {
                        continue;
                    }
                    let mut state = builds::State::default();
                    state.load_art_now();
                    let mut config = config.clone();
                    if let Some(id) = open {
                        state.update(builds::Message::Open(id.into()), &mut config);
                    }
                    let scene = builds::Scene { theme, dict, pace: Pace::POSED, config: &config, following: "" };
                    let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                    let file = dir.join(format!("{name}-{tag}.png"));
                    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
                }
                // A aba Minha build: o convite, a build seguida (no nível 20), um item aberto e o "Trocar de build".
                for (name, follows, step) in [
                    ("minha-build-vazia", false, None),
                    ("minha-build-sem-pob", false, None),
                    ("minha-build", true, None),
                    ("minha-build-item", true, Some(mine::Message::Slot("weapon".into()))),
                    ("minha-build-grupos", true, None),
                    ("minha-build-trocar", true, Some(mine::Message::Choose)),
                    ("minha-build-lista", true, Some(mine::Message::Stages)),
                    ("minha-build-contas", true, None),
                    ("minha-build-sobre", true, Some(mine::Message::Pane(mine::Pane::About))),
                ] {
                    if only.as_deref().is_some_and(|wanted| !name.starts_with(wanted)) {
                        continue;
                    }
                    let mut config = config.clone();
                    if follows {
                        config.follow.active_id.clone_from(if name == "minha-build-contas" { &planner } else { &followed });
                    }
                    let mut state = mine::State::default();
                    if let Some(step) = step {
                        state.update(step);
                    }
                    // A segunda etapa, com os grupos de gemas todos abertos.
                    if name == "minha-build-grupos" {
                        if let Some(stage) = desk.active(&config).and_then(|build| build.stages.get(1)) {
                            state.update(mine::Message::Pick(stage.id.clone()));
                            state.update(mine::Message::Groups(stage.id.clone(), stage.groups.len()));
                        }
                    }
                    let art = desk.active(&config).and_then(|build| catalog.art_for(&build.class_name, &build.ascendancy));
                    let scene = mine::Scene {
                        theme,
                        dict,
                        pace: Pace::POSED,
                        config: &config,
                        desk: &desk,
                        pob: if matches!(name, "minha-build-vazia" | "minha-build-trocar" | "minha-build-contas") { &pob } else { &sem_pob },
                        sub: (name == "minha-build-contas").then_some(pob::Sub::Compare),
                        closes_in: None,
                        level: Some(20),
                        art,
                        data: &data,
                        catalog: gde_ui::app::Tab::catalog_shown(),
                    };
                    let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                    let file = dir.join(format!("{name}-{tag}.png"));
                    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("gde-capturas-minha-build-{}", std::process::id())));
    println!("capturas em {}", dir.display());
}
