//! A hora do lugar do jogador, para o que se lê com os olhos: o CSV das campanhas e as passadas do Atlas.
//!
//! O app grava tudo em UTC. O fuso do sistema vem do `jiff`: no Linux, a variável `TZ` ou o `/etc/localtime`; no
//! Windows, o fuso escolhido no sistema, com a base de fusos que o crate leva dentro (o Windows não tem a dele). Até a
//! revisão para o Windows (03/12/2026), o arquivo TZif era lido aqui à mão, e o Windows não tem arquivo nenhum. Sem fuso
//! legível, vale UTC.

use std::sync::OnceLock;

use jiff::tz::TimeZone;
use jiff::Timestamp;

use gde_core::UiLang;

use crate::log::civil_from_days;

const DAY: i64 = 86_400;

/// Dia e hora de um lugar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Moment {
    fn of(local_seconds: i64) -> Self {
        let (year, month, day) = civil_from_days(local_seconds.div_euclid(DAY));
        let clock = local_seconds.rem_euclid(DAY) as u32;
        Self { year, month, day, hour: clock / 3600, minute: clock / 60 % 60, second: clock % 60 }
    }

    /// Como o `toLocaleString()` do app em Electron: `01/12/2026, 18:11:43` ou `12/1/2026, 6:11:43 PM`.
    pub fn full(&self, lang: UiLang) -> String {
        let Self { year, month, day, hour, minute, second } = *self;
        match lang {
            UiLang::PtBr => format!("{day:02}/{month:02}/{year}, {hour:02}:{minute:02}:{second:02}"),
            UiLang::En => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let hour = match hour % 12 {
                    0 => 12,
                    hour => hour,
                };
                format!("{month}/{day}/{year}, {hour}:{minute:02}:{second:02} {half}")
            }
        }
    }

    /// Só a hora e o minuto: `18:11` ou `6:11 PM`. É o "toca às" dos alarmes.
    pub fn time(&self, lang: UiLang) -> String {
        let Self { hour, minute, .. } = *self;
        match lang {
            UiLang::PtBr => format!("{hour:02}:{minute:02}"),
            UiLang::En => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let hour = match hour % 12 {
                    0 => 12,
                    hour => hour,
                };
                format!("{hour}:{minute:02} {half}")
            }
        }
    }

    /// O mesmo dia do calendário (para o "Hoje" do diário de trocas).
    pub fn same_day(&self, other: &Self) -> bool {
        (self.year, self.month, self.day) == (other.year, other.month, other.day)
    }

    /// Só o dia e o mês: `01/12` ou `12/01`.
    pub fn short(&self, lang: UiLang) -> String {
        match lang {
            UiLang::PtBr => format!("{:02}/{:02}", self.day, self.month),
            UiLang::En => format!("{:02}/{:02}", self.month, self.day),
        }
    }
}

/// O momento local de um instante, em milissegundos desde a época.
pub fn local(millis: i64) -> Moment {
    static ZONE: OnceLock<TimeZone> = OnceLock::new();
    in_zone(millis, ZONE.get_or_init(|| TimeZone::try_system().unwrap_or(TimeZone::UTC)))
}

/// O momento de um instante num fuso. Instante fora do que o `jiff` alcança (o ano ±9999) vai em UTC.
fn in_zone(millis: i64, zone: &TimeZone) -> Moment {
    let Ok(instant) = Timestamp::from_millisecond(millis) else { return Moment::of(millis.div_euclid(1000)) };
    let civil = zone.to_datetime(instant);
    let number = |value: i8| u32::try_from(value).unwrap_or(0);
    Moment {
        year: i64::from(civil.year()),
        month: number(civil.month()),
        day: number(civil.day()),
        hour: number(civil.hour()),
        minute: number(civil.minute()),
        second: number(civil.second()),
    }
}

/// Os milissegundos de um instante escrito como o `toISOString()` escreve. `None` para o que não é isso.
pub fn millis_of_iso(text: &str) -> Option<i64> {
    let text = text.trim().strip_suffix('Z')?;
    let (date, clock) = text.split_once('T')?;
    let mut date = date.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let (clock, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
    let mut clock = clock.splitn(3, ':').map(str::parse::<i64>);
    let (hour, minute, second) = (clock.next()?.ok()?, clock.next()?.ok()?, clock.next()?.ok()?);
    let valid = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..=60).contains(&second);
    let millis: i64 = format!("{fraction:0<3}").get(..3)?.parse().ok()?;
    valid.then(|| {
        let seconds = days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 + second;
        seconds * 1000 + millis
    })
}

/// (ano, mês, dia) → dia desde 1970-01-01. O inverso do [`civil_from_days`].
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(text: &str) -> i64 {
        millis_of_iso(text).unwrap()
    }

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    #[test]
    fn le_o_instante_que_o_app_grava() {
        for millis in [0, 1, 1_764_547_200_000, 1_709_164_800_123, 951_782_400_000, 1_796_167_903_304] {
            assert_eq!(millis_of_iso(&crate::log::iso_from_millis(millis)), Some(millis));
        }
        assert_eq!(millis_of_iso("2026-12-01T21:11:43Z"), Some(1_796_159_503_000));
        assert_eq!(millis_of_iso("2026-12-01T21:11:43.5Z"), Some(1_796_159_503_500));
        for ruim in ["", "ontem", "2026-12-01", "2026-13-01T00:00:00Z", "2026-12-01T25:00:00Z", "2026-12-01T00:00Z"] {
            assert_eq!(millis_of_iso(ruim), None, "{ruim:?}");
        }
    }

    #[test]
    fn escreve_como_o_app_atual_em_cada_idioma() {
        let tarde = Moment { year: 2026, month: 12, day: 1, hour: 18, minute: 11, second: 43 };
        assert_eq!(tarde.full(UiLang::PtBr), "01/12/2026, 18:11:43");
        assert_eq!(tarde.full(UiLang::En), "12/1/2026, 6:11:43 PM");
        assert_eq!(tarde.short(UiLang::PtBr), "01/12");
        assert_eq!(tarde.short(UiLang::En), "12/01");
        let meia_noite = Moment { hour: 0, ..tarde };
        assert_eq!(meia_noite.full(UiLang::En), "12/1/2026, 12:11:43 AM");
        assert_eq!(Moment { hour: 12, ..tarde }.full(UiLang::En), "12/1/2026, 12:11:43 PM");
        assert_eq!(tarde.time(UiLang::PtBr), "18:11");
        assert_eq!(tarde.time(UiLang::En), "6:11 PM");
        assert_eq!(meia_noite.time(UiLang::PtBr), "00:11");
        assert_eq!(meia_noite.time(UiLang::En), "12:11 AM");
        assert!(tarde.same_day(&meia_noite));
        assert!(!tarde.same_day(&Moment { day: 2, ..tarde }));
        assert!(!tarde.same_day(&Moment { year: 2025, ..tarde }), "o mesmo dia de outro ano não é hoje");
    }

    /// Os mesmos instantes que a leitura à mão do TZif cobria: o horário de verão dos dois hemisférios e o fuso de meia
    /// hora. A base de fusos é a do sistema no Linux e a embutida no Windows.
    #[test]
    fn o_horario_de_verao_de_cada_lugar() {
        let hora = |nome: &str, quando: &str| in_zone(utc(quando), &zone(nome)).hour;
        assert_eq!(hora("America/Sao_Paulo", "2026-12-01T21:11:43Z"), 18);
        assert_eq!(hora("Asia/Kolkata", "1970-01-01T00:00:00Z"), 5, "fuso de meia hora");
        for (quando, horas) in [
            ("2026-03-08T06:59:59Z", 1),  // ainda -5
            ("2026-03-08T07:00:00Z", 3),  // já -4
            ("2026-11-01T05:59:59Z", 1),  // ainda -4
            ("2026-11-01T06:00:00Z", 1),  // já -5
        ] {
            assert_eq!(hora("America/New_York", quando), horas, "Nova York em {quando}");
        }
        for (quando, horas) in [("2026-03-29T00:59:59Z", 0), ("2026-03-29T01:00:00Z", 2)] {
            assert_eq!(hora("Europe/Lisbon", quando), horas, "Lisboa em {quando}");
        }
        // Hemisfério sul: o verão atravessa o ano-novo.
        for (quando, horas) in [("2026-01-01T00:00:00Z", 11), ("2026-06-01T00:00:00Z", 10)] {
            assert_eq!(hora("Australia/Sydney", quando), horas, "Sydney em {quando}");
        }
        let virada = in_zone(utc("2026-12-31T23:00:00Z"), &zone("Australia/Sydney"));
        assert_eq!((virada.year, virada.month, virada.day, virada.hour), (2027, 1, 1, 10));
    }

    /// Instante que o `jiff` não alcança não derruba: vai em UTC.
    #[test]
    fn instante_fora_do_alcance_nao_derruba() {
        for millis in [i64::MIN, i64::MAX, -400_000_000_000_000, 400_000_000_000_000] {
            let _ = in_zone(millis, &zone("America/Sao_Paulo"));
            let _ = local(millis);
        }
        assert_eq!(in_zone(0, &TimeZone::UTC), Moment { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 });
    }

    /// Nesta máquina, contra o `date` do sistema, em instantes dos dois lados do ano. Sem o `date` (o Windows), não
    /// confere nada.
    #[test]
    fn bate_com_o_date_do_sistema() {
        for segundos in [0_i64, 1_000_000_000, 1_500_000_000, 1_540_000_000, 1_767_225_600, 1_796_159_503] {
            let saida = std::process::Command::new("date")
                .args(["-d", &format!("@{segundos}"), "+%Y-%m-%d %H:%M:%S"])
                .output();
            let Ok(saida) = saida else { return };
            let m = local(segundos * 1000);
            let nosso = format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                m.year, m.month, m.day, m.hour, m.minute, m.second
            );
            assert_eq!(nosso, String::from_utf8_lossy(&saida.stdout).trim(), "{segundos}");
        }
    }
}
