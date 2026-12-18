//! A pasta das builds seguidas (`<dados>/follow/<id>.json`), a mesma do app em Electron do `upstream`.
//!
//! Porte da parte de disco do `follow-store.cjs` (MIT). As regras do arquivo (o que entra, o que é recusado, quais
//! apagar) são do `gde_core::follow::store`; aqui só se lê, grava e lista. Gravação atômica, como o `JsonStore`.
//!
//! Ao lado da build colada (por código, XML ou link de site de código) fica o texto dela, `<id>.xml`: é o que o PoB2 abre
//! para fazer as contas do Comparar e da Buscar upgrade. A build da pasta do PoB2 é lida de lá mesmo, e a do planner do
//! Maxroll não tem XML.

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gde_core::follow::store::{self, MAX_FILE_BYTES};
use gde_core::follow::FollowBuild;
use gde_core::pob::MAX_BUILD_BYTES;

/// A pasta das builds seguidas.
#[derive(Debug, Clone)]
pub struct FollowStore {
    dir: PathBuf,
}

impl FollowStore {
    /// `<dados>/follow`, criada se faltar.
    pub fn new(data_dir: &Path) -> Self {
        let dir = data_dir.join("follow");
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn xml_file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.xml"))
    }

    /// O XML guardado da build colada; `None` quando ela não tem (a da pasta do PoB2, a do Maxroll, a colada antes de
    /// 18/12/2026).
    pub fn xml(&self, id: &str) -> Option<PathBuf> {
        (store::valid_id(id)).then(|| self.xml_file(id)).filter(|file| file.is_file())
    }

    /// Guarda o XML da build colada. `false` quando o id não serve, o texto é maior que o que se lê de volta ou o disco
    /// recusou.
    pub fn save_xml(&self, id: &str, xml: &str) -> bool {
        store::valid_id(id) && xml.len() as u64 <= MAX_BUILD_BYTES && self.write(&self.xml_file(id), xml)
    }

    /// Grava de uma vez só: o arquivo nunca fica pela metade.
    fn write(&self, file: &Path, text: &str) -> bool {
        let mut tmp = file.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        if fs::create_dir_all(&self.dir).is_err() || fs::write(&tmp, text.as_bytes()).is_err() || fs::rename(&tmp, file).is_err() {
            let _ = fs::remove_file(&tmp);
            return false;
        }
        true
    }

    /// Um id novo, que ainda não está na pasta.
    pub fn new_id(&self) -> String {
        loop {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(now);
            let bytes = hasher.finish().to_le_bytes();
            let id = store::new_id(now, [bytes[0], bytes[1], bytes[2]]);
            if !self.file(&id).exists() {
                return id;
            }
        }
    }

    /// A build pelo id; `None` quando não existe, está grande demais ou não é uma build seguida.
    pub fn load(&self, id: &str) -> Option<FollowBuild> {
        if !store::valid_id(id) {
            return None;
        }
        let file = self.file(id);
        if fs::metadata(&file).ok()?.len() > MAX_FILE_BYTES {
            return None;
        }
        store::parse(&fs::read_to_string(file).ok()?)
    }

    /// Os ids guardados, do mais novo para o mais antigo.
    pub fn list(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else { return Vec::new() };
        let mut found: Vec<(SystemTime, String)> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let id = name.strip_suffix(".json")?.to_owned();
                store::valid_id(&id).then_some(())?;
                Some((entry.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), id))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// Grava a build e apaga as mais antigas além das que ficam. `false` quando ela não passaria na leitura ou o disco
    /// recusou.
    pub fn save(&self, build: &FollowBuild) -> bool {
        let Some(text) = store::to_json(build) else { return false };
        if !self.write(&self.file(&build.id), &text) {
            return false;
        }
        let saved = self.list();
        for old in store::to_prune(&saved, &build.id) {
            self.remove(old);
        }
        true
    }

    /// Apaga uma build e o XML dela (a que não existe não é erro).
    pub fn remove(&self, id: &str) {
        if store::valid_id(id) {
            let _ = fs::remove_file(self.xml_file(id));
            let _ = fs::remove_file(self.file(id));
        }
    }
}

/// Quando o arquivo foi mudado, em ms desde 1970 (como o `mtimeMs` do Node); 0 quando não dá para saber.
pub fn modified_ms(path: &Path) -> f64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_millis() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gde_core::follow::{Gem, Group, Source, Stage, FOLLOW_FORMAT};

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-follow-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn build(id: &str) -> FollowBuild {
        FollowBuild {
            format: FOLLOW_FORMAT,
            id: id.into(),
            name: "B".into(),
            source: Source::default(),
            stages: vec![Stage {
                id: "1".into(),
                groups: vec![Group { label: String::new(), enabled: true, gems: vec![Gem { name: "Spark".into(), ..Gem::default() }] }],
                ..Stage::default()
            }],
            ..FollowBuild::default()
        }
    }

    #[test]
    fn grava_le_e_apaga_as_antigas() {
        let dir = pasta("loja");
        let loja = FollowStore::new(&dir);
        let id = loja.new_id();
        assert!(store::valid_id(&id));
        assert!(loja.save(&build(&id)));
        assert_eq!(loja.load(&id), Some(build(&id)));
        assert_eq!(loja.load("nao-existe"), None);
        assert_eq!(loja.load("../config"), None);
        for n in 0..6 {
            std::thread::sleep(std::time::Duration::from_millis(15));
            assert!(loja.save(&build(&format!("b{n}"))));
        }
        let ids = loja.list();
        assert_eq!(ids.len(), store::BUILDS_KEPT, "{ids:?}");
        assert_eq!(ids[0], "b5");
        assert!(!ids.contains(&id), "a mais antiga saiu");
        loja.remove("b5");
        assert!(loja.load("b5").is_none());
        let empty = FollowBuild { stages: Vec::new(), ..build("vazia") };
        assert!(!loja.save(&empty), "build sem etapa não é gravada");
        let _ = fs::remove_dir_all(&dir);
    }

    /// O XML da build colada mora ao lado dela, sai com ela (apagada ou por ser das mais antigas) e não vira uma build da
    /// lista.
    #[test]
    fn o_xml_da_build_colada_sai_com_ela() {
        let dir = pasta("xml");
        let loja = FollowStore::new(&dir);
        assert!(loja.save(&build("a")));
        assert_eq!(loja.xml("a"), None, "sem XML, a build segue valendo para as etapas");
        assert!(loja.save_xml("a", "<PathOfBuilding2/>"));
        let file = loja.xml("a").expect("guardado");
        assert_eq!(fs::read_to_string(&file).unwrap(), "<PathOfBuilding2/>");
        assert_eq!(loja.list(), ["a"], "o XML não conta como build");
        assert!(!loja.save_xml("../fora", "x"), "o id vira nome de arquivo");
        assert_eq!(loja.xml("../fora"), None);
        for n in 0..store::BUILDS_KEPT {
            std::thread::sleep(std::time::Duration::from_millis(15));
            assert!(loja.save(&build(&format!("b{n}"))));
        }
        assert!(!file.exists(), "a build mais antiga saiu, e o XML dela também");
        assert!(loja.save_xml("b1", "x"));
        loja.remove("b1");
        assert_eq!(loja.xml("b1"), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
