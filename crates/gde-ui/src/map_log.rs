//! As passadas pelos mapas e as opções da busca de waystones, no arquivo `mapas.json`.
//!
//! O app em Electron guarda as duas coisas dentro do navegador embutido (`localStorage`), onde o porte não
//! alcança: aqui elas ganham um arquivo próprio, ao lado do `config.json`. Só este app o lê.
//!
//! Tudo vem do `Client.txt`, que o próprio jogo grava. Nada é lido da tela nem da memória do jogo.

use serde_json::{json, Value};

use gde_core::data::AtlasMap;
use gde_core::maps::{MapRun, MapTracker, SearchOptions};
use gde_platform::{JsonStore, Signal};

pub struct MapLog {
    tracker: MapTracker,
    search: SearchOptions,
    store: JsonStore,
}

impl MapLog {
    /// Abre com o que está guardado. Não grava nada.
    pub fn open(store: JsonStore) -> Self {
        let file = store.read().unwrap_or(Value::Null);
        let search: SearchOptions = serde_json::from_value(file["search"].clone()).unwrap_or_default();
        // Uma passada ilegível não leva as outras junto.
        let runs: Vec<MapRun> = match &file["runs"] {
            Value::Array(runs) => {
                runs.iter().filter_map(|run| serde_json::from_value(run.clone()).ok()).collect()
            }
            _ => Vec::new(),
        };
        Self { tracker: MapTracker::from_runs(runs), search: search.sane(), store }
    }

    pub fn tracker(&self) -> &MapTracker {
        &self.tracker
    }

    pub fn search(&self) -> SearchOptions {
        self.search
    }

    pub fn set_search(&mut self, search: SearchOptions) {
        self.search = search.sane();
        self.save();
    }

    /// Um sinal do log.
    pub fn signal(&mut self, signal: &Signal, maps: &[AtlasMap], now: i64) {
        match signal {
            Signal::Area { area_id, initial: true, .. } => self.tracker.already_in(area_id, maps),
            Signal::Area { area_id, area_level, seed, initial: false } => {
                let before = self.tracker.runs.clone();
                self.tracker.on_area(area_id, *area_level, seed.as_deref(), now, maps);
                if self.tracker.runs != before {
                    self.save();
                }
            }
            Signal::Death => {
                let before = self.tracker.runs.last().map(|run| run.deaths);
                self.tracker.on_death();
                if self.tracker.runs.last().map(|run| run.deaths) != before {
                    self.save();
                }
            }
            Signal::Login => self.leave(now),
            Signal::LevelUp { .. } | Signal::StatusChanged => {}
        }
    }

    /// O jogador saiu do jogo, ou o app está saindo: o tempo da passada aberta vai para o arquivo.
    pub fn leave(&mut self, now: i64) {
        let before = self.tracker.runs.last().map(|run| run.secs);
        self.tracker.left(now);
        if self.tracker.runs.last().map(|run| run.secs) != before {
            self.save();
        }
    }

    /// Joga o histórico fora. Quem pede confirmação é a tela.
    pub fn clear(&mut self) {
        self.tracker.clear();
        self.save();
    }

    fn save(&self) {
        // Por cima do que já estava: chave que este app não conhece volta intacta.
        let mut file = self.store.read().filter(Value::is_object).unwrap_or_else(|| json!({}));
        file["search"] = json!(self.search);
        file["runs"] = json!(self.tracker.to_save());
        let _ = self.store.write(&file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::GameData;

    const T0: i64 = 1_764_547_200_000;

    struct Mesa {
        dir: std::path::PathBuf,
        data: GameData,
    }

    impl Mesa {
        fn nova(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-mapas-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self { dir, data: crate::game_data_once().clone() }
        }

        fn abre(&self) -> MapLog {
            MapLog::open(JsonStore::new(&self.dir, "mapas"))
        }

        fn arquivo(&self) -> std::path::PathBuf {
            self.dir.join("mapas.json")
        }

        fn entra(&self, log: &mut MapLog, area: &str, semente: &str, segundos: i64) {
            let sinal =
                Signal::Area { area_id: area.into(), area_level: 79, seed: Some(semente.into()), initial: false };
            log.signal(&sinal, &self.data.atlas_maps, T0 + segundos * 1000);
        }

        fn mapa(&self) -> (String, String) {
            let id = self.data.atlas_maps[0].id.clone();
            (format!("Map{id}"), id)
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn abrir_nao_grava_nada() {
        let mesa = Mesa::nova("abrir");
        let log = mesa.abre();
        assert!(!mesa.arquivo().exists());
        assert_eq!(log.search(), SearchOptions::default());
        assert!(log.tracker().runs.is_empty());
    }

    #[test]
    fn a_passada_soma_as_idas_e_voltas_e_sobrevive_a_fechar_o_app() {
        let mesa = Mesa::nova("passada");
        let (area, id) = mesa.mapa();
        let mut log = mesa.abre();
        mesa.entra(&mut log, &area, "1", 0);
        mesa.entra(&mut log, "HideoutFelled", "9", 60);
        mesa.entra(&mut log, &area, "1", 100);
        log.signal(&Signal::Death, &mesa.data.atlas_maps, T0 + 110_000);
        mesa.entra(&mut log, "HideoutFelled", "9", 130);
        assert_eq!(log.tracker().runs.len(), 1, "o portal volta para a mesma passada");

        let de_novo = mesa.abre();
        let stats = de_novo.tracker().stats_of(&id, 0);
        assert_eq!((stats.runs, stats.avg_secs, stats.deaths), (1, 90, 1));
    }

    /// O app abriu com o jogador já dentro do mapa: é o mapa de agora, mas não se sabe desde quando.
    #[test]
    fn o_historico_do_log_nao_vira_passada() {
        let mesa = Mesa::nova("historico");
        let (area, id) = mesa.mapa();
        let mut log = mesa.abre();
        let sinal = Signal::Area { area_id: area, area_level: 79, seed: Some("1".into()), initial: true };
        log.signal(&sinal, &mesa.data.atlas_maps, T0);
        assert_eq!(log.tracker().current.as_ref().unwrap().id, id);
        log.leave(T0 + 600_000);
        assert!(log.tracker().runs.is_empty() && !mesa.arquivo().exists());
    }

    /// Sair do jogo no meio do mapa (ou fechar o app) fecha a passada.
    #[test]
    fn sair_fecha_a_passada_aberta() {
        let mesa = Mesa::nova("sair");
        let (area, id) = mesa.mapa();
        for sair in [true, false] {
            let mut log = mesa.abre();
            log.clear();
            mesa.entra(&mut log, &area, "1", 0);
            if sair {
                log.signal(&Signal::Login, &mesa.data.atlas_maps, T0 + 45_000);
            } else {
                log.leave(T0 + 45_000);
            }
            assert!(log.tracker().current.is_none());
            assert_eq!(mesa.abre().tracker().stats_of(&id, 0).avg_secs, 45, "pelo login: {sair}");
            // A tela de login avisa mais de uma vez: a segunda não soma de novo.
            log.leave(T0 + 90_000);
            assert_eq!(log.tracker().runs[0].secs, 45);
        }
    }

    #[test]
    fn as_opcoes_da_busca_ficam_guardadas_e_na_faixa() {
        let mesa = Mesa::nova("busca");
        let mut log = mesa.abre();
        log.set_search(SearchOptions { avoid: false, avoid_skulls: 9, min_stars: -1, all: true, ..Default::default() });
        let esperado =
            SearchOptions { avoid: false, avoid_skulls: 3, find: true, min_stars: 1, all: true, ..Default::default() };
        assert_eq!(log.search(), esperado);
        assert_eq!(mesa.abre().search(), esperado);
    }

    #[test]
    fn arquivo_estranho_nao_derruba_nem_apaga_o_que_se_salva() {
        let mesa = Mesa::nova("estranho");
        std::fs::create_dir_all(&mesa.dir).unwrap();
        for texto in ["", "[]", "{", "{\"runs\": 3, \"search\": \"x\"}"] {
            std::fs::write(mesa.arquivo(), texto).unwrap();
            let log = mesa.abre();
            assert!(log.tracker().runs.is_empty(), "{texto}");
            assert_eq!(log.search(), SearchOptions::default(), "{texto}");
        }
        std::fs::write(
            mesa.arquivo(),
            r#"{"futuro":7,"runs":[{"mapId":"a","secs":30,"level":70},5,{"mapId":"b","secs":"x"}]}"#,
        )
        .unwrap();
        let mut log = mesa.abre();
        assert_eq!(log.tracker().runs.len(), 1, "só a legível");
        log.set_search(SearchOptions::default());
        let gravado: Value = serde_json::from_str(&std::fs::read_to_string(mesa.arquivo()).unwrap()).unwrap();
        assert_eq!(gravado["futuro"], 7, "chave desconhecida volta intacta");
    }
}
