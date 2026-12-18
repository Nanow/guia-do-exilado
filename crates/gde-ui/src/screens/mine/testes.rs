use super::*;

use gde_core::follow::Source;
use gde_core::UiLang;

/// A build de exemplo das capturas: várias etapas, gemas, itens e notas.
const BUILD: &str = include_str!("../../../examples/dados/build-exemplo.xml");

fn config(lang: UiLang) -> AppConfig {
    gde_core::config::prepare(None, lang).config
}

/// Uma mesa com a build de exemplo guardada; devolve a pasta (para apagar) e o id.
fn desk_with_build(name: &str) -> (std::path::PathBuf, FollowDesk, String) {
    let pasta = std::env::temp_dir().join(format!("gde-mine-{name}-{}", std::process::id()));
    let mut desk = FollowDesk::open(&pasta, crate::game_data_once());
    let fonte = Source { kind: SourceKind::Paste, url: "https://pobb.in/x".into() };
    let id = desk.import(BUILD, fonte, None, 1.0).expect("a build de exemplo entra");
    (pasta, desk, id)
}

/// As chaves que a tela monta em tempo de execução (o singular dos contadores e a raridade); as outras saem do código.
const MONTADAS: &[&str] = &[
    "follow.sum.skills.one", "follow.sum.supports.one", "follow.sum.out.one", "follow.items.new.one", "follow.tree.total.one",
    "follow.points.plus.one", "follow.head.left.one", "follow.rarity.normal", "follow.rarity.magic", "follow.rarity.rare",
    "follow.rarity.unique",
];

/// Todo texto que a Minha build pede existe nos dois idiomas: as chaves saem do próprio código da tela.
#[test]
fn todo_texto_da_tela_existe_nos_dois_idiomas() {
    let codigo = [include_str!("mod.rs"), include_str!("frame.rs"), include_str!("parts.rs")].concat();
    let no_codigo = codigo.split('"').skip(1).step_by(2).filter(|texto| {
        ["follow.", "pob.", "nav.", "set."].iter().any(|area| texto.starts_with(area))
            && !texto.ends_with('.')
            && texto.chars().all(|letra| letra.is_ascii_alphanumeric() || letra == '.')
    });
    let chaves: HashSet<&str> = no_codigo.chain(MONTADAS.iter().copied()).collect();
    assert!(chaves.len() > 90, "a leitura do código achou só {}", chaves.len());
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for chave in &chaves {
            assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
        }
    }
}

/// O resumo de cada etapa encurta com as palavras do nome oficial, no idioma do jogo.
#[test]
fn o_resumo_usa_os_nomes_do_jogo() {
    let dict = Dictionary::new(UiLang::PtBr).with_game(gde_core::config::GameNames::Pt);
    assert_eq!(dict.tp("follow.sum.skills", &[("n", "3")]), "3 habilidades");
    assert_eq!(dict.t("follow.sum.supports.one"), "1 reforço");
    let dict = dict.with_game(gde_core::config::GameNames::En);
    assert_eq!(dict.tp("follow.sum.supports", &[("n", "2")]), "2 supports");
    assert!(dict.t("follow.items.noCalc").starts_with("Flasks e Charms"));
}

#[test]
fn seguir_pelo_campo_e_parar_com_dois_cliques() {
    let mut tela = State::default();
    assert_eq!(tela.update(Message::Import), Action::None, "campo vazio não importa");
    tela.update(Message::Draft("  https://pobb.in/abc  ".into()));
    assert_eq!(tela.update(Message::Import), Action::Import("https://pobb.in/abc".into()));
    tela.waiting(false);
    assert_eq!(tela.update(Message::Import), Action::None, "esperando o site, não pede de novo");
    tela.done("follow.ok", true);
    assert!(tela.draft.is_empty(), "deu certo: o campo esvazia");

    assert_eq!(tela.update(Message::Unfollow), Action::None, "o primeiro clique só pede o segundo");
    assert!(tela.stop_sure);
    assert_eq!(tela.update(Message::Unfollow), Action::Follow(String::new()));
    tela.update(Message::Unfollow);
    tela.update(Message::Choose);
    assert!(!tela.stop_sure, "outro clique no meio desarma o parar");

    assert_eq!(tela.update(Message::Pasted(Some("   ".into()))), Action::None);
    assert_eq!(tela.status.as_ref().map(|(key, _)| key.as_str()), Some("follow.err.clipboard"));
    assert_eq!(tela.update(Message::Pasted(Some(" codigo ".into()))), Action::Import("codigo".into()));
}

#[test]
fn o_nivel_da_etapa_so_aceita_numero_de_1_a_100() {
    let mut tela = State::default();
    tela.update(Message::LevelDraft("e1".into(), "4a2".into()));
    assert_eq!(tela.levels["e1"], "42");
    assert_eq!(tela.update(Message::LevelSave("e1".into())), Action::Level("e1".into(), Some(42)));
    tela.update(Message::LevelDraft("e1".into(), "".into()));
    assert_eq!(tela.update(Message::LevelSave("e1".into())), Action::Level("e1".into(), None), "vazio volta ao da build");
    tela.update(Message::LevelDraft("e1".into(), "999".into()));
    assert_eq!(tela.update(Message::LevelSave("e1".into())), Action::Level("e1".into(), None));
    assert_eq!(tela.update(Message::LevelSave("e1".into())), Action::None, "sem nada digitado, nada a gravar");
}

#[test]
fn atualizar_espera_entre_um_clique_e_outro() {
    let mut tela = State::default();
    assert_eq!(tela.update(Message::Refresh), Action::Refresh);
    tela.done("follow.refresh.same", true);
    assert_eq!(tela.update(Message::Refresh), Action::None, "logo depois, não pede de novo ao site");
    assert_eq!(tela.status.as_ref().map(|(key, _)| key.as_str()), Some("follow.err.wait"));
    tela.refreshed = Instant::now().checked_sub(REFRESH_GAP + Duration::from_secs(1));
    assert_eq!(tela.update(Message::Refresh), Action::Refresh);
}

#[test]
fn escolher_etapa_e_abrir_um_item() {
    let mut tela = State::default();
    tela.update(Message::Slot("ring1".into()));
    tela.update(Message::Slot("ring1".into()));
    assert_eq!(tela.slot.as_deref(), Some("ring1"), "o item aberto só muda por outro: o painel nunca fica vazio");
    tela.update(Message::Stages);
    assert!(tela.listing);
    tela.update(Message::Pick("2".into()));
    assert_eq!(tela.picked.as_deref(), Some("2"));
    assert!(tela.slot.is_none() && !tela.listing, "outra etapa, outro equipamento, e a lista fecha");
    tela.update(Message::Here);
    assert!(tela.picked.is_none(), "de volta à do nível");
    tela.update(Message::Pick("2".into()));
    tela.update(Message::Pane(Pane::Notes));
    tela.done("follow.ok", true);
    assert!(tela.picked.is_none() && tela.pane == Pane::Gems, "build nova volta à etapa do nível, nas gemas");
}

/// Uma caixa aberta por vez, e o que leva às subabas do PoB2 sai como pedido à raiz.
#[test]
fn as_caixas_e_os_pedidos_de_subaba() {
    let mut tela = State::default();
    tela.update(Message::Stages);
    tela.update(Message::Choose);
    assert!(tela.choosing && !tela.listing, "o Trocar de build fecha a lista das etapas");
    tela.close_popovers();
    assert!(!tela.choosing);
    assert_eq!(tela.update(Message::Open(Some(pob::Sub::Upgrade))), Action::Sub(Some(pob::Sub::Upgrade)));
    assert_eq!(tela.update(Message::Open(None)), Action::Sub(None));
    assert_eq!(tela.update(Message::Upgrade("Ring 2".into())), Action::Upgrade("Ring 2".into()));
    assert_eq!(tela.update(Message::TestHere("Belt".into())), Action::TestHere("Belt".into()));
}

/// O "Ver {slot} em Etapas" fala o nome do PoB2; o equipamento, o da build. O segundo conjunto de armas cai na arma.
#[test]
fn o_slot_do_comparar_abre_o_do_equipamento() {
    for (do_pob2, do_guia) in [("Ring 2", "ring2"), ("Body Armour", "body"), ("Weapon 1", "weapon"), ("Weapon 2 Swap", "offhand")] {
        let mut tela = State::default();
        tela.update(Message::Pick("3".into()));
        tela.show_slot(do_pob2);
        assert_eq!(tela.slot.as_deref(), Some(do_guia), "{do_pob2}");
        assert!(tela.picked.is_none(), "o item é o da etapa de agora");
        assert_eq!(parts::calc_slot(do_guia).as_deref(), Some(gde_core::pob::weapon_set_of(do_pob2).0), "a ida e a volta");
    }
    assert!(parts::calc_slot("flask1").is_none(), "frasco fica fora das contas");
}

#[test]
fn so_a_build_do_maxroll_se_atualiza() {
    let (pasta, mut desk, id) = desk_with_build("atualiza");
    let build = desk.get(&id).expect("guardada").clone();
    assert!(!can_refresh(&build), "pobb.in: o código é o mesmo para sempre");
    let mut maxroll = build.clone();
    maxroll.source = Source { kind: SourceKind::Maxroll, url: "https://maxroll.gg/poe2/planner/abc123".into() };
    assert!(can_refresh(&maxroll));
    maxroll.source.url = "https://maxroll.gg/poe2/build-guides/grim-spire".into();
    assert!(can_refresh(&maxroll), "o guia também: o Guia acha o planner nele");
    maxroll.source.url = "https://maxroll.gg/poe2/pob/abc".into();
    assert!(!can_refresh(&maxroll), "código do PoB2 no Maxroll: não muda");
    desk.remove(&id);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Um PoB2 de mentira com a build de exemplo salva (ou sem nenhuma), já procurado.
fn pob_com(pasta: &std::path::Path, builds: bool) -> pob::State {
    let salvas = pasta.join("userdata/Path of Building (PoE2)/Builds");
    std::fs::create_dir_all(&salvas).unwrap();
    std::fs::write(pasta.join("Launch.lua"), "-- PoB2").unwrap();
    std::fs::write(pasta.join("manifest.xml"), "<PoBVersion><Version number=\"0.26.0\"/>").unwrap();
    if builds {
        std::fs::write(salvas.join("Exemplo.xml"), BUILD).unwrap();
    }
    let mut state = pob::State::default();
    state.compare.scan(&pasta.display().to_string());
    state
}

/// As três subabas montam em toda situação: sem build, com a do PoB2, com a do planner (sem o XML) e sem o PoB2; com a
/// lista das etapas, o "Trocar de build", cada item e cada painel abertos; larga, estreita e nos dois idiomas.
#[test]
fn a_tela_monta_em_toda_vista() {
    let (pasta, mut desk, id) = desk_with_build("tela");
    let data = crate::game_data_once();
    let com_builds = pob_com(&pasta.join("pob"), true);
    let sem_builds = pob_com(&pasta.join("pob-vazio"), false);
    let nenhum = pob::State::default();
    let arquivo = com_builds.compare.builds()[0].path.clone();
    let do_pob2 = desk.import_file(&arquivo, 2.0).expect("a build do PoB2 entra");
    assert!(desk.get(&id).is_some() && desk.get(&do_pob2).is_some());
    let stages: Vec<String> = desk.get(&id).expect("guardada").stages.iter().map(|stage| stage.id.clone()).collect();
    assert!(stages.len() > 2, "a build de exemplo tem várias etapas");
    let mut cfg = config(UiLang::PtBr);
    for lang in UiLang::ALL {
        cfg.ui.lang = lang;
        let dict = Dictionary::new(lang);
        for (largura, catalog, level) in [(1600.0, true, None), (1320.0, false, Some(30)), (1200.0, false, Some(1)), (800.0, true, Some(100))] {
            for (pob, ativa) in [(&com_builds, ""), (&com_builds, do_pob2.as_str()), (&com_builds, id.as_str()), (&sem_builds, id.as_str()), (&nenhum, id.as_str()), (&nenhum, "")] {
                cfg.follow.active_id = ativa.to_owned();
                let ver = |tela: &State, cfg: &AppConfig, sub: Option<pob::Sub>| {
                    let theme = Theme::for_width(largura);
                    let scene =
                        Scene { theme, dict, pace: Pace::STILL, config: cfg, desk: &desk, pob, sub, closes_in: Some(4), level, art: None, data, catalog };
                    let _ = tela.view(scene);
                };
                let mut tela = State::default();
                for sub in [None, Some(pob::Sub::Compare), Some(pob::Sub::Upgrade)] {
                    ver(&tela, &cfg, sub);
                    tela.update(Message::Choose);
                    tela.update(Message::Unfollow);
                    tela.done("follow.err.net", false);
                    ver(&tela, &cfg, sub);
                    tela.close_popovers();
                    ver(&tela, &cfg, sub);
                }
                if ativa != id {
                    continue;
                }
                tela.update(Message::Stages);
                ver(&tela, &cfg, None);
                for stage in &stages {
                    tela.update(Message::Pick(stage.clone()));
                    for slot in ["weapon", "body", "ring1", "amulet", "flask1"] {
                        tela.update(Message::Slot(slot.into()));
                        ver(&tela, &cfg, None);
                    }
                    // Os grupos de gemas abertos, um a um e todos; as notas e o "Sobre".
                    tela.update(Message::Group(stage.clone(), 0));
                    ver(&tela, &cfg, None);
                    tela.update(Message::Groups(stage.clone(), 12));
                    for pane in [Pane::Notes, Pane::About, Pane::Gems] {
                        tela.update(Message::Pane(pane));
                        ver(&tela, &cfg, None);
                    }
                }
                // O card desligado e sem tecla.
                cfg.follow.enabled = false;
                ver(&tela, &cfg, None);
                cfg.follow.enabled = true;
                cfg.hotkeys.follow_build = String::new();
                ver(&tela, &cfg, None);
                cfg.hotkeys.follow_build = "Alt+B".into();
            }
        }
    }
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn os_grupos_de_gemas_abrem_e_fecham() {
    let mut tela = State::default();
    let etapa = String::from("e1");
    assert!(tela.groups.is_empty(), "todos fechados ao abrir");
    tela.update(Message::Group(etapa.clone(), 1));
    assert!(tela.groups.contains(&(etapa.clone(), 1)));
    tela.update(Message::Group(etapa.clone(), 1));
    assert!(tela.groups.is_empty(), "o segundo clique fecha");
    // "Abrir todos" com um já aberto abre o resto; de novo, fecha todos (os da outra etapa ficam).
    tela.update(Message::Group(etapa.clone(), 0));
    tela.update(Message::Group("e2".into(), 0));
    tela.update(Message::Groups(etapa.clone(), 3));
    assert!((0..3).all(|index| tela.groups.contains(&(etapa.clone(), index))));
    tela.update(Message::Groups(etapa.clone(), 3));
    assert!(!tela.groups.iter().any(|(id, _)| *id == etapa));
    assert!(tela.groups.contains(&("e2".to_owned(), 0)), "a outra etapa não muda");
    // Build nova: tudo fechado de novo.
    tela.done("follow.ok", true);
    assert!(tela.groups.is_empty());
}
