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
    let mut desk = FollowDesk::open(&pasta, &gde_core::GameData::load().expect("dados do jogo"));
    let fonte = Source { kind: SourceKind::Paste, url: "https://pobb.in/x".into() };
    let id = desk.import(BUILD, fonte, None, 1.0).expect("a build de exemplo entra");
    (pasta, desk, id)
}

const CHAVES: &[&str] = &[
    "nav.myBuild", "follow.empty.title", "follow.empty.text", "follow.empty.or", "follow.empty.library",
    "follow.import.label", "follow.import.other", "follow.import.sites", "follow.import.busy", "follow.paste.ph",
    "follow.paste.hint", "follow.paste", "follow.fetching", "follow.ok", "follow.pick.title", "follow.pick.none",
    "follow.pick.settings", "follow.pick.filter", "follow.pick.empty", "follow.pick.more", "follow.pick.hint",
    "follow.err.clipboard", "follow.err.notFound", "follow.err.wait", "follow.err.net", "follow.head.noName",
    "follow.head.level", "follow.head.current", "follow.head.next", "follow.head.imported", "follow.head.refresh",
    "follow.head.stopSure", "follow.refresh.wait", "follow.refresh.ok", "follow.refresh.same", "follow.refresh.cant",
    "follow.change", "follow.unfollow", "follow.openSource", "follow.src.file", "follow.src.xml", "follow.src.code",
    "follow.src.pobbin", "follow.src.ninja", "follow.src.maxroll", "follow.src.mobalytics", "follow.src.site",
    "follow.stage.you", "follow.stage.level", "follow.stage.levelPh", "follow.stage.skippedNote", "follow.stage.levelLabel",
    "follow.stages.title", "follow.stages.hint", "follow.legend.skills", "follow.legend.supports", "follow.legend.out",
    "follow.sum.skills", "follow.sum.skills.one", "follow.sum.supports", "follow.sum.supports.one",
    "follow.sum.same", "follow.skip", "follow.unskip", "follow.noStages",
    "follow.stageEmpty", "follow.stageN", "follow.picked", "follow.picked.points", "follow.picked.points.one", "follow.gems.openAll",
    "follow.gems.closeAll", "follow.gems.out", "follow.gems.newHint",
    "follow.gems.off", "follow.new", "follow.items.box", "follow.items.count", "follow.items.count.one", "follow.items.charms",
    "follow.items.changes", "follow.rarity.normal", "follow.rarity.magic", "follow.rarity.rare", "follow.rarity.unique",
    "follow.items.new", "follow.items.new.one",
    "follow.items.hint", "follow.items.noMods", "follow.tree.points", "follow.tree.points.one",
    "follow.tree.added", "follow.tree.added.one", "follow.tree.total", "follow.tree.total.one", "follow.notes.stage",
    "follow.notes.build", "follow.how.title", "follow.how.s1", "follow.how.s1.d", "follow.how.s1.noCatalog",
    "follow.how.s2", "follow.how.s2.d",
    "follow.how.s3", "follow.how.s3.d", "follow.how.s4", "follow.how.s4.d", "follow.how.s5", "follow.how.s5.d",
    "follow.how.noKey", "follow.card.inline", "follow.card.show", "follow.card.hide", "follow.noKey",
    "follow.off.settings", "follow.saved", "follow.follow", "follow.remove", "follow.kept", "set.gear",
    "follow.lib.following", "follow.lib.hint", "follow.lib.manual",
];

#[test]
fn todo_texto_da_tela_existe_nos_dois_idiomas() {
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for chave in CHAVES {
            assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
        }
    }
}

/// Com a aba Builds fora do cabeçalho (18/12/2026), o "Como seguir" não manda o jogador para ela; os outros passos não
/// mudam.
#[test]
fn sem_a_aba_builds_o_como_seguir_nao_a_cita() {
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        assert!(parts::step_text(dict, 1, "Alt+B", true).contains("Builds"), "com a aba, o Seguir dela ({})", lang.tag());
        assert!(!parts::step_text(dict, 1, "Alt+B", false).contains("Builds"), "sem a aba, nada dela ({})", lang.tag());
        for step in 2..=5 {
            assert_eq!(parts::step_text(dict, step, "Alt+B", false), parts::step_text(dict, step, "Alt+B", true));
        }
        assert!(parts::step_text(dict, 4, "Alt+B", false).contains("Alt+B"), "o atalho ainda entra no passo 4");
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
    assert_eq!(dict.t("follow.items.charms"), "Flasks · Charms");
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
    assert_eq!(tela.slot.as_deref(), Some("ring1"));
    tela.update(Message::Slot("ring1".into()));
    assert!(tela.slot.is_none(), "de novo, fecha");
    tela.update(Message::Slot("ring1".into()));
    tela.update(Message::Pick("2".into()));
    assert_eq!(tela.picked.as_deref(), Some("2"));
    assert!(tela.slot.is_none(), "outra etapa, outro equipamento");
    tela.done("follow.ok", true);
    assert!(tela.picked.is_none(), "build nova volta à etapa do nível");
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

#[test]
fn a_tela_monta_em_toda_vista() {
    let (pasta, desk, id) = desk_with_build("tela");
    let mut cfg = config(UiLang::PtBr);
    let data = gde_core::GameData::load().expect("dados do jogo");
    let stages: Vec<String> = desk.get(&id).expect("guardada").stages.iter().map(|stage| stage.id.clone()).collect();
    assert!(stages.len() > 2, "a build de exemplo tem várias etapas");
    for lang in UiLang::ALL {
        cfg.ui.lang = lang;
        let dict = Dictionary::new(lang);
        for (largura, catalog) in [(1600.0, true), (1600.0, false), (1200.0, false), (800.0, true)] {
            for level in [None, Some(1), Some(30), Some(100)] {
                // Com e sem a aba Builds no cabeçalho: o convite e o "Como seguir" mudam com ela.
                fn scene<'a>(largura: f32, dict: Dictionary, cfg: &'a AppConfig, desk: &'a FollowDesk, level: Option<u32>, data: &'a gde_core::GameData, catalog: bool) -> Scene<'a> {
                    let theme = Theme::for_width(largura);
                    Scene { theme, dict, pace: Pace::STILL, config: cfg, desk, pob_builds: &[], level, art: None, data, catalog }
                }
                // Sem build seguida: o convite.
                cfg.follow.active_id = String::new();
                let mut tela = State::default();
                let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                // Com ela: o cabeçalho, os blocos e a etapa do nível.
                cfg.follow.active_id.clone_from(&id);
                let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                // Cada etapa escolhida, com cada item aberto, e o "Trocar" aberto.
                tela.update(Message::Choose);
                tela.update(Message::Unfollow);
                for stage in &stages {
                    tela.update(Message::Pick(stage.clone()));
                    let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                    for slot in ["weapon", "body", "ring1", "amulet", "flask1"] {
                        tela.update(Message::Slot(slot.into()));
                        let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                    }
                    // Os grupos de gemas abertos, um a um e todos.
                    tela.update(Message::Group(stage.clone(), 0));
                    let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                    tela.update(Message::Groups(stage.clone(), 12));
                    let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                }
                // O card desligado e sem tecla.
                cfg.follow.enabled = false;
                let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
                cfg.follow.enabled = true;
                cfg.hotkeys.follow_build = String::new();
                let _ = tela.view(scene(largura, dict, &cfg, &desk, level, &data, catalog));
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
