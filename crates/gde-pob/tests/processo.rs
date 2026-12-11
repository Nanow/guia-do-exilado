//! O cliente com o processo de verdade (`gde-pob-motor`, o mesmo laço do `guia-do-exilado --pob`) e o PoB2 de mentira de
//! `tests/pob-falso`: abrir, comparar, a queda no meio, o prazo estourado e o fechamento depois de parado.

// O `clippy.toml` libera o `unwrap` dentro dos `#[test]`; aqui os ajudantes de fora deles também são só de teste.
#![expect(clippy::unwrap_used, reason = "os ajudantes deste arquivo também são só de teste")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use gde_pob::{Client, Code, Timeouts};

const BUILD: &str = r#"<PathOfBuilding2><Build level="90" className="Witch" ascendClassName="Infernalist">
    <PlayerStat stat="Life" value="1000"/></Build></PathOfBuilding2>"#;

const ELMO: &str = "Item Class: Helmets\nRarity: Rare\nTeste Elmo\nKnight Armet\n--------\n+120 to maximum Life\n";

/// O PoB2 de mentira copiado para uma pasta de teste, com uma build fora dele.
struct Mesa(PathBuf);

impl Mesa {
    fn nova(nome: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("gde-pob-processo-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copiar(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pob-falso"), &dir.join("PoB2"));
        fs::create_dir_all(dir.join("builds")).unwrap();
        fs::write(dir.join("builds/minha.xml"), BUILD).unwrap();
        Self(dir)
    }

    fn programa(&self) -> PathBuf {
        self.0.join("PoB2")
    }

    fn build(&self) -> PathBuf {
        self.0.join("builds/minha.xml")
    }
}

impl Drop for Mesa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copiar(de: &Path, para: &Path) {
    fs::create_dir_all(para).unwrap();
    for entrada in fs::read_dir(de).unwrap() {
        let entrada = entrada.unwrap();
        let destino = para.join(entrada.file_name());
        if entrada.file_type().unwrap().is_dir() {
            copiar(&entrada.path(), &destino);
        } else {
            fs::copy(entrada.path(), destino).unwrap();
        }
    }
}

fn cliente(prazo_curto: Duration) -> Client {
    Client::new(|| Command::new(env!("CARGO_BIN_EXE_gde-pob-motor")))
        .with_timeouts(Timeouts { heavy: Duration::from_secs(30), light: prazo_curto, shutdown: Duration::from_secs(3) })
}

#[test]
fn abre_na_primeira_chamada_compara_e_fecha() {
    let mesa = Mesa::nova("abre");
    let mut cliente = cliente(Duration::from_secs(10));
    assert!(!cliente.is_running(), "nada abre antes da primeira chamada");
    assert_eq!(cliente.evaluate(ELMO).unwrap_err().code, Code::NoBuildLoaded);
    assert_eq!(cliente.load_build(&mesa.build()).unwrap_err().code, Code::NotOpen, "sem a pasta do PoB2");
    assert!(!cliente.is_running());

    let status = cliente.open(&mesa.programa()).unwrap();
    assert_eq!(status.version.as_deref(), Some("9.9.9"));
    assert!(cliente.is_running());
    let resumo = cliente.load_build(&mesa.build()).unwrap();
    assert_eq!((resumo.class.as_str(), resumo.player("Life")), ("Witch", Some(1000.0)));
    let comparacao = cliente.evaluate(ELMO).unwrap();
    assert_eq!(comparacao.delta(&comparacao.slots[0], "Life", false), Some(70.0));
    assert!(cliente.stderr_tail().iter().all(|linha| !linha.contains("de-mentira")), "o Settings.xml nunca foi lido");

    // Parado há mais que o limite: fecha, e a próxima chamada abre de novo sozinha.
    assert!(!cliente.close_if_idle(Duration::from_secs(3600)));
    assert!(cliente.close_if_idle(Duration::ZERO));
    assert!(!cliente.is_running());
    assert!(cliente.evaluate(ELMO).is_ok(), "abre, abre o PoB2 e carrega a build de novo");
    cliente.close();
    assert!(!cliente.is_running());
}

#[cfg(unix)]
#[test]
fn depois_de_uma_queda_abre_de_novo_sozinho() {
    let mesa = Mesa::nova("queda");
    let mut cliente = cliente(Duration::from_secs(10));
    cliente.open(&mesa.programa()).unwrap();
    cliente.load_build(&mesa.build()).unwrap();
    let pid = cliente.pid().expect("aberto");
    // A queda: o processo morre de fora, como um travamento do LuaJIT.
    assert!(Command::new("kill").arg("-9").arg(pid.to_string()).status().unwrap().success());
    std::thread::sleep(Duration::from_millis(200));
    let comparacao = cliente.evaluate(ELMO).expect("um processo novo, com a pasta e a build de antes");
    assert_eq!(comparacao.slots[0].slot, "Helmet");
    assert_ne!(cliente.pid(), Some(pid));
}

#[test]
fn prazo_estourado_fecha_o_processo_e_o_proximo_pedido_funciona() {
    let mesa = Mesa::nova("prazo");
    let mut cliente = cliente(Duration::from_millis(1500));
    cliente.open(&mesa.programa()).unwrap();
    cliente.load_build(&mesa.build()).unwrap();
    // O PoB2 de mentira entra num laço sem fim com este item.
    let travado = "Item Class: Helmets\nRarity: Rare\nTRAVAR\nKnight Armet\n";
    let erro = cliente.evaluate(travado).unwrap_err();
    assert_eq!(erro.code, Code::WorkerTimeout, "{erro}");
    assert!(erro.message.contains("evaluate"), "{erro}");
    assert!(!cliente.is_running(), "fechado à força");
    assert!(cliente.evaluate(ELMO).is_ok());
}

#[test]
fn pasta_errada_e_executavel_que_nao_existe() {
    let mesa = Mesa::nova("errada");
    let mut cliente = cliente(Duration::from_secs(10));
    assert_eq!(cliente.open(&mesa.0).unwrap_err().code, Code::PobPathInvalid);
    let mut sem_motor = Client::new(|| Command::new("/nao/existe/gde-pob-motor"));
    let erro = sem_motor.open(&mesa.programa()).unwrap_err();
    assert_eq!(erro.code, Code::WorkerDied, "{erro}");
}

#[test]
fn a_busca_de_upgrades_pelo_processo() {
    use gde_core::pob::trade::{StatWeight, WeightOptions};

    let mesa = Mesa::nova("busca");
    let mut cliente = cliente(Duration::from_secs(10));
    let padrao = WeightOptions::default();
    assert_eq!(cliente.trade_query("Helmet", None, &[], padrao).unwrap_err().code, Code::NoBuildLoaded);
    assert!(!cliente.is_running(), "sem build, nem abre");
    cliente.open(&mesa.programa()).unwrap();
    cliente.load_build(&mesa.build()).unwrap();

    let anel = cliente.trade_query("Ring 1", None, &[StatWeight::new("Life", 1.0)], padrao).unwrap();
    assert_eq!((anel.category.as_str(), anel.pob_category.as_str()), ("accessory.ring", "Ring"));
    assert_eq!(anel.mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["explicit.stat_3299347043", "explicit.stat_4220027924"]);
    let elmo = cliente.trade_query("Helmet", Some(ELMO), &[], padrao).unwrap();
    assert!(elmo.temporary);
    assert_eq!(elmo.item.map(|i| i.name), Some("Teste Elmo".to_owned()));
    let comparacao = cliente.evaluate(ELMO).unwrap();
    assert_eq!(comparacao.slots[0].replacing.as_deref(), Some("Elmo Velho"), "o item copiado não ficou no slot");
    assert_eq!(cliente.trade_query("Weapon 1", None, &[], padrao).unwrap_err().code, Code::SlotEmpty);

    // Cada anúncio só no slot da busca.
    let anel = "Item Class: Rings\nRarity: Magic\nAnel Teste\nGold Ring\n--------\n+30 to maximum Life\n";
    assert_eq!(cliente.evaluate(anel).unwrap().slots.len(), 2);
    let so_um = cliente.evaluate_in(anel, Some("Ring 2")).unwrap();
    assert_eq!(so_um.slots.iter().map(|s| s.slot.as_str()).collect::<Vec<_>>(), ["Ring 2"]);
}

/// A habilidade principal escolhida no Guia vai em cada pedido: o processo que abre de novo (depois de fechar parado)
/// calcula com ela, e a build no disco não muda.
#[test]
fn a_habilidade_escolhida_vale_depois_de_fechar() {
    const BUILD_HABILIDADES: &str = r#"<PathOfBuilding2><Build level="96" className="Druid" ascendClassName="Oracle"
        mainSocketGroup="2"><PlayerStat stat="Life" value="1000"/></Build><Skills><SkillSet id="1">
        <Skill enabled="true" dps="3000"><Gem nameSpec="Volcano"/></Skill>
        <Skill enabled="true" dps="1200"><Gem nameSpec="Tornado"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let mesa = Mesa::nova("habilidade");
    fs::write(mesa.build(), BUILD_HABILIDADES).unwrap();
    let mut cliente = cliente(Duration::from_secs(10));
    cliente.open(&mesa.programa()).unwrap();
    assert_eq!(cliente.load_build(&mesa.build()).unwrap().player("CombinedDPS"), Some(1200.0));
    let lista = cliente.skills().unwrap();
    let linhas: Vec<(&str, Option<f64>)> = lista.iter().map(|s| (s.name.as_str(), s.dps)).collect();
    assert_eq!(linhas, [("Volcano", Some(3000.0)), ("Tornado", Some(1200.0))]);
    cliente.set_main(Some(1));
    assert_eq!(cliente.summary().unwrap().player("CombinedDPS"), Some(3000.0));
    assert!(cliente.close_if_idle(Duration::ZERO));
    let comparacao = cliente.evaluate(ELMO).unwrap();
    assert_eq!(comparacao.before.player.get("CombinedDPS"), Some(&3000.0), "o processo novo recebe a escolha");
    cliente.set_main(None);
    assert_eq!(cliente.summary().unwrap().player("CombinedDPS"), Some(1200.0));
    assert_eq!(fs::read_to_string(mesa.build()).unwrap(), BUILD_HABILIDADES);
    cliente.close();
}
