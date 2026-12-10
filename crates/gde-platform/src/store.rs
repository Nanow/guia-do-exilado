//! Persistência simples em JSON dentro da pasta de dados do jogador.
//!
//! Porte de `electron/store.cjs`: mesmo nome de arquivo, mesma gravação atômica (grava em `.tmp` e
//! renomeia), mesmo recado em caso de erro — devolve `None` em vez de explodir.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

/// Um arquivo JSON da pasta de dados (`config.json`, `state.json`, `widgets.json`).
#[derive(Debug, Clone)]
pub struct JsonStore {
    file: PathBuf,
}

impl JsonStore {
    /// Abre (sem ler) o arquivo `<dir>/<name>.json`, criando a pasta se faltar.
    pub fn new(dir: impl AsRef<Path>, name: &str) -> Self {
        let dir = dir.as_ref();
        let _ = fs::create_dir_all(dir);
        Self { file: dir.join(format!("{name}.json")) }
    }

    pub fn path(&self) -> &Path {
        &self.file
    }

    /// Lê o arquivo. `None` quando não existe ou não é JSON válido — igual ao `catch` do app em Electron.
    pub fn read(&self) -> Option<Value> {
        let text = fs::read_to_string(&self.file).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Grava com 2 espaços de recuo (como o `JSON.stringify(data, null, 2)` de hoje).
    ///
    /// Primeiro em `<arquivo>.tmp`, depois renomeia: uma queda de energia no meio da gravação
    /// deixa o arquivo antigo inteiro em vez de um arquivo cortado.
    pub fn write<T: Serialize>(&self, data: &T) -> io::Result<()> {
        self.write_text(data).map(drop)
    }

    /// Como [`JsonStore::write`], e devolve o texto gravado: quem precisa lembrar do que está no arquivo não precisa
    /// lê-lo de volta.
    pub fn write_text<T: Serialize>(&self, data: &T) -> io::Result<String> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        let tmp = self.file.with_extension("json.tmp");
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&tmp, text.as_bytes())?;
        fs::rename(&tmp, &self.file)?;
        Ok(text)
    }

    /// Guarda uma cópia do arquivo ao lado (`<nome>.ilegivel.json`) antes de ele ser regravado com algo trocado: o que o
    /// app não conseguiu ler continua ali para o jogador. Uma cópia que já exista não é substituída: o primeiro original
    /// é o que importa.
    pub fn set_aside(&self) -> io::Result<PathBuf> {
        let aside = self.file.with_extension("ilegivel.json");
        if !aside.exists() {
            fs::copy(&self.file, &aside)?;
        }
        Ok(aside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-teste-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn grava_e_le_de_volta() {
        let dir = pasta_de_teste("store");
        let store = JsonStore::new(&dir, "config");
        assert_eq!(store.read(), None, "arquivo que não existe vem como None");
        store.write(&json!({ "a": 1 })).unwrap();
        assert_eq!(store.read(), Some(json!({ "a": 1 })));
        assert!(store.path().ends_with("config.json"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn arquivo_quebrado_vem_como_none_sem_derrubar() {
        let dir = pasta_de_teste("quebrado");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), b"{ isso nao e json").unwrap();
        assert_eq!(JsonStore::new(&dir, "config").read(), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_gravacao_nao_deixa_o_tmp_para_tras() {
        let dir = pasta_de_teste("tmp");
        let store = JsonStore::new(&dir, "state");
        store.write(&json!({ "b": 2 })).unwrap();
        assert!(!dir.join("state.json.tmp").exists(), "o .tmp tem de ser renomeado");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_arquivo_consertado_fica_guardado_ao_lado() {
        let dir = pasta_de_teste("aside");
        let store = JsonStore::new(&dir, "config");
        fs::write(store.path(), b"{ \"original\": 7.5 }").unwrap();
        let guardado = store.set_aside().unwrap();
        assert!(guardado.ends_with("config.ilegivel.json"), "{}", guardado.display());
        assert_eq!(fs::read_to_string(&guardado).unwrap(), "{ \"original\": 7.5 }");

        // O primeiro guardado é o que importa: uma segunda vez não passa por cima dele.
        fs::write(store.path(), b"{}").unwrap();
        store.set_aside().unwrap();
        assert_eq!(fs::read_to_string(&guardado).unwrap(), "{ \"original\": 7.5 }");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn grava_com_dois_espacos_como_o_app_atual() {
        let dir = pasta_de_teste("recuo");
        let store = JsonStore::new(&dir, "config");
        store.write(&json!({ "ui": { "lang": "pt-BR" } })).unwrap();
        let texto = fs::read_to_string(store.path()).unwrap();
        assert!(texto.contains("\n  \"ui\": {"), "{texto}");
        let _ = fs::remove_dir_all(&dir);
    }
}
