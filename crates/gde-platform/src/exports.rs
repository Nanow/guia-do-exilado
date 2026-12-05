//! Os arquivos que o app entrega ao jogador: hoje, o CSV das campanhas.
//!
//! Ficam na pasta de sempre do app em Electron, `Documentos/Guia do Exilado`, e não na pasta de dados: são do jogador,
//! para abrir numa planilha.

use std::io;
use std::path::{Path, PathBuf};

/// O nome do arquivo das campanhas, o mesmo do app em Electron.
pub const CAMPAIGNS: &str = "campanhas-poe2.csv";

/// A pasta, pelo nome que o app em Electron usa.
const FOLDER: &str = "Guia do Exilado";

/// Onde os arquivos ficam. Com `GDE_USER_DATA` (perfil de teste) vão para dentro dele, e não para os Documentos
/// de verdade.
pub fn dir() -> PathBuf {
    if std::env::var_os("GDE_USER_DATA").is_some_and(|dir| !dir.is_empty()) {
        return crate::paths::data_dir().join(FOLDER);
    }
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(crate::paths::data_dir)
        .join(FOLDER)
}

/// Grava uma planilha e devolve onde ela ficou. Com a marca de UTF-8 no começo: sem ela o Excel troca os acentos.
pub fn save_csv(dir: &Path, name: &str, content: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file = dir.join(name);
    // Como nos JSON: grava ao lado e renomeia, para nunca sobrar um arquivo pela metade.
    let aside = dir.join(format!(".{name}.tmp"));
    std::fs::write(&aside, format!("\u{feff}{content}"))?;
    std::fs::rename(&aside, &file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grava_com_a_marca_de_utf8_e_sem_deixar_sobra() {
        let dir = std::env::temp_dir().join(format!("gde-teste-csv-{}", std::process::id())).join("Guia do Exilado");
        let _ = std::fs::remove_dir_all(&dir);
        let file = save_csv(&dir, CAMPAIGNS, "\"Interlúdio\"").unwrap();
        assert_eq!(file, dir.join(CAMPAIGNS));
        let bytes = std::fs::read(&file).unwrap();
        assert!(bytes.starts_with(&[0xef, 0xbb, 0xbf]));
        assert!(String::from_utf8(bytes).unwrap().ends_with("\"Interlúdio\""));
        save_csv(&dir, CAMPAIGNS, "de novo").unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "só o CSV");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn a_pasta_tem_o_nome_do_app() {
        assert!(dir().ends_with(FOLDER));
    }
}
