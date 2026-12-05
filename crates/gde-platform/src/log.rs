//! Log de diagnóstico (`<pasta de dados>/debug.log`), para investigar problemas relatados.
//!
//! Porte de `dlog()` do `electron/main.cjs`: mesma linha (carimbo ISO + o texto), mesmo giro em
//! 512 KiB (o antigo vira `debug.log.old`), mesmo silêncio em caso de erro — log não derruba o app.
//!
//! # Regra de privacidade
//!
//! **Nunca** escreva tecla nenhuma aqui. Os atalhos no Linux dependem de ler `/dev/input`, que é ler
//! o teclado inteiro do sistema; o filtro é no instante do evento e nada do que foi digitado entra em
//! arquivo — nem neste. Ver `docs/SEGURANCA.md` e `docs/PRIVACIDADE.md`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tamanho em que o log gira (igual ao app em Electron).
const MAX_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone)]
pub struct DebugLog {
    file: PathBuf,
}

impl DebugLog {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self { file: dir.as_ref().join("debug.log") }
    }

    pub fn path(&self) -> &Path {
        &self.file
    }

    /// Escreve uma linha. Erro de disco é ignorado de propósito.
    pub fn line(&self, text: &str) {
        let _ = self.try_line(text);
    }

    fn try_line(&self, text: &str) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        if fs::metadata(&self.file).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
            let _ = fs::rename(&self.file, self.file.with_extension("log.old"));
        }
        let mut file = OpenOptions::new().create(true).append(true).open(&self.file)?;
        // A linha inteira numa única escrita: no modo de atalho pelo compositor existem
        // **dois** processos do Guia escrevendo aqui, e um `writeln!` com formato sai em vários
        // pedaços — as linhas dos dois acabariam embaralhadas no meio.
        file.write_all(format!("{} {text}\n", iso_now()).as_bytes())
    }
}

/// A pasta de um teste que escreve no registro: só dele, e apagada quando ele acaba, passe ou falhe. Sem isto, cada
/// rodada da bateria deixava dezenas de `gde-teste-*` no `/tmp`.
#[cfg(test)]
pub(crate) struct PastaDeTeste(PathBuf);

#[cfg(test)]
impl PastaDeTeste {
    /// `gde-teste-<nome>-<processo>-<conta>`: os testes rodam ao mesmo tempo, e cada um fica com a sua pasta.
    pub(crate) fn nova(nome: &str) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static CONTA: AtomicU32 = AtomicU32::new(0);
        let conta = CONTA.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("gde-teste-{nome}-{}-{conta}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }

    /// O registro desta pasta.
    pub(crate) fn log(&self) -> DebugLog {
        DebugLog::new(&self.0)
    }
}

#[cfg(test)]
impl Drop for PastaDeTeste {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Agora em UTC, no formato do `new Date().toISOString()` do app em Electron.
pub fn iso_now() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    iso_from_millis(millis)
}

/// `1970-01-01T00:00:00.000Z` a partir dos milissegundos desde a época.
///
/// Feito à mão para o porte não precisar de uma biblioteca de datas só por causa do log.
/// O algoritmo é o `civil_from_days` do Howard Hinnant, que vale para qualquer ano.
pub fn iso_from_millis(millis: i64) -> String {
    // `div_euclid`/`rem_euclid` para datas antes de 1970 caírem no dia anterior, não no seguinte.
    let days = millis.div_euclid(86_400_000);
    let in_day = millis.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let seconds = in_day / 1000;
    let (hour, minute, second) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    let millis_of_second = in_day % 1000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis_of_second:03}Z")
}

/// Dia desde 1970-01-01 → (ano, mês, dia).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64; // [0, 146096]
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365; // [0, 399]
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100); // [0, 365]
    let mp = (5 * day_of_year + 2) / 153; // [0, 11] com março = 0
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carimbo_igual_ao_toisostring() {
        // Valores conferidos contra `new Date(ms).toISOString()`.
        assert_eq!(iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_from_millis(1), "1970-01-01T00:00:00.001Z");
        assert_eq!(iso_from_millis(1_764_547_200_000), "2025-12-01T00:00:00.000Z");
        assert_eq!(iso_from_millis(1_767_225_599_999), "2025-12-31T23:59:59.999Z");
        // 29 de fevereiro: ano bissexto de verdade (2024) e o salto de século (2000).
        assert_eq!(iso_from_millis(1_709_164_800_000), "2024-02-29T00:00:00.000Z");
        assert_eq!(iso_from_millis(951_782_400_000), "2000-02-29T00:00:00.000Z");
        // Antes da época: o resto negativo tem de virar para o dia anterior.
        assert_eq!(iso_from_millis(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn duas_linhas_de_processos_diferentes_nao_se_misturam() {
        // O modo do compositor faz dois processos escreverem no mesmo arquivo.
        let pasta = PastaDeTeste::nova("log2");
        let um = pasta.log();
        let outro = pasta.log();
        for _ in 0..50 {
            um.line("primeiro processo");
            outro.line("segundo processo");
        }
        let texto = fs::read_to_string(um.path()).unwrap();
        for linha in texto.lines() {
            assert!(
                linha.ends_with("primeiro processo") || linha.ends_with("segundo processo"),
                "linha partida pela metade: {linha:?}"
            );
        }
        assert_eq!(texto.lines().count(), 100);
    }

    #[test]
    fn escreve_a_linha_e_gira_em_512_kib() {
        let pasta = PastaDeTeste::nova("log");
        let log = pasta.log();

        log.line("abriu");
        let texto = fs::read_to_string(log.path()).unwrap();
        assert!(texto.ends_with(" abriu\n"), "{texto:?}");
        assert!(texto.starts_with("20"), "o carimbo vem primeiro: {texto:?}");

        fs::write(log.path(), vec![b'x'; (MAX_BYTES + 1) as usize]).unwrap();
        log.line("depois do giro");
        assert!(log.path().with_extension("log.old").exists(), "o log cheio tem de virar .old");
        assert!(fs::read_to_string(log.path()).unwrap().ends_with(" depois do giro\n"));
    }
}
