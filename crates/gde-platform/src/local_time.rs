//! A hora do lugar do jogador, para o que se lê com os olhos: o CSV das campanhas e as passadas do Atlas.
//!
//! O app grava tudo em UTC. O fuso vem do arquivo do sistema (`/etc/localtime`, formato TZif, RFC 8536), lido
//! aqui mesmo: uma biblioteca de datas inteira só para isto não se paga. O que passa da última mudança anotada
//! no arquivo segue a regra escrita no fim dele (`EST5EDT,M3.2.0,M11.1.0`). Sem fuso legível, vale UTC.

use std::path::PathBuf;
use std::sync::OnceLock;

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

    /// Como o `toLocaleString()` do app atual: `01/12/2026, 18:11:43` ou `12/1/2026, 6:11:43 PM`.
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
    static ZONE: OnceLock<Zone> = OnceLock::new();
    let seconds = millis.div_euclid(1000);
    Moment::of(seconds + ZONE.get_or_init(Zone::system).offset(seconds))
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

// ───────────────────────── o fuso ─────────────────────────

/// Um fuso: as mudanças conhecidas e a regra do que vem depois delas.
#[derive(Debug, Clone, Default, PartialEq)]
struct Zone {
    /// A partir de que instante vale cada diferença, em ordem.
    changes: Vec<(i64, i64)>,
    /// O que vale antes da primeira mudança.
    first: i64,
    rule: Option<Rule>,
}

impl Zone {
    /// O fuso do sistema: a variável `TZ`, se for o nome de um arquivo, ou o `/etc/localtime`.
    fn system() -> Self {
        let named = std::env::var("TZ").ok().map(|name| name.trim_start_matches(':').to_owned());
        let file = match named.as_deref() {
            None => PathBuf::from("/etc/localtime"),
            // Vazio quer dizer UTC.
            Some("") => return Self::default(),
            Some(path) if path.starts_with('/') => PathBuf::from(path),
            Some(name) if name.contains("..") => return Self::default(),
            Some(name) => PathBuf::from("/usr/share/zoneinfo").join(name),
        };
        std::fs::read(file).ok().and_then(|bytes| Self::parse(&bytes)).unwrap_or_default()
    }

    /// Quantos segundos a hora local está à frente da UTC neste instante.
    fn offset(&self, seconds: i64) -> i64 {
        let after = self.changes.partition_point(|(since, _)| *since <= seconds);
        match (after == self.changes.len(), &self.rule) {
            (true, Some(rule)) => rule.offset(seconds),
            _ => after.checked_sub(1).map_or(self.first, |last| self.changes[last].1),
        }
    }

    /// Lê um arquivo TZif. A versão 1 (32 bits) é pulada quando há a seguinte, que tem tudo o que ela tem.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let header = Header::read(bytes)?;
        if header.version == 0 {
            return Self::block(bytes.get(HEADER..)?, &header, 4).map(|(zone, _)| zone);
        }
        let rest = bytes.get(HEADER + header.size(4)..)?;
        let header = Header::read(rest)?;
        let (mut zone, end) = Self::block(rest.get(HEADER..)?, &header, 8)?;
        let footer = rest.get(HEADER + end..).and_then(|footer| std::str::from_utf8(footer).ok());
        zone.rule = footer.and_then(|footer| Rule::parse(footer.trim()));
        Some(zone)
    }

    /// Um bloco de dados, com os instantes de `width` bytes. Devolve também onde ele acaba.
    fn block(bytes: &[u8], header: &Header, width: usize) -> Option<(Self, usize)> {
        let times = header.times * width;
        let offset_of = |kind: usize| -> Option<i64> {
            let at = times + header.times + kind * 6;
            (kind < header.kinds).then(|| number(bytes.get(at..at + 4)?)).flatten()
        };
        let changes = (0..header.times)
            .map(|index| {
                let since = number(bytes.get(index * width..(index + 1) * width)?)?;
                Some((since, offset_of(usize::from(*bytes.get(times + index)?))?))
            })
            .collect::<Option<Vec<_>>>()?;
        Some((Self { changes, first: offset_of(0)?, rule: None }, header.size(width)))
    }
}

/// Um inteiro com sinal, do byte mais alto para o mais baixo, de 4 ou 8 bytes.
fn number(bytes: &[u8]) -> Option<i64> {
    match bytes.len() {
        4 => Some(i64::from(i32::from_be_bytes(bytes.try_into().ok()?))),
        8 => Some(i64::from_be_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

const HEADER: usize = 44;

struct Header {
    version: u8,
    utc: usize,
    standard: usize,
    leaps: usize,
    times: usize,
    kinds: usize,
    chars: usize,
}

impl Header {
    fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.get(..4)? != b"TZif" {
            return None;
        }
        let count = |index: usize| -> Option<usize> {
            let at = 20 + index * 4;
            // Um arquivo de fuso tem centenas de itens: um número enorme é arquivo estragado.
            number(bytes.get(at..at + 4)?).and_then(|n| usize::try_from(n).ok()).filter(|n| *n < 1 << 20)
        };
        Some(Self {
            version: *bytes.get(4)?,
            utc: count(0)?,
            standard: count(1)?,
            leaps: count(2)?,
            times: count(3)?,
            kinds: count(4)?,
            chars: count(5)?,
        })
    }

    /// O tamanho do bloco de dados deste cabeçalho.
    fn size(&self, width: usize) -> usize {
        self.times * (width + 1)
            + self.kinds * 6
            + self.chars
            + self.leaps * (width + 4)
            + self.standard
            + self.utc
    }
}

/// A regra do fim do arquivo: a diferença de sempre e, se houver, a do horário de verão.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    standard: i64,
    summer: Option<Summer>,
}

#[derive(Debug, Clone, PartialEq)]
struct Summer {
    offset: i64,
    starts: Turn,
    ends: Turn,
}

/// Quando o horário muda: o `week`-ésimo `weekday` (domingo = 0) do mês, nesta hora. A semana 5 é a última.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    month: i64,
    week: i64,
    weekday: i64,
    at: i64,
}

impl Rule {
    /// `BRT3`, `<-03>3`, `EST5EDT,M3.2.0,M11.1.0`. As duas formas raras de data (`J60` e `60`) não são usadas
    /// por fuso nenhum de hoje: com elas vale só a diferença de sempre.
    fn parse(text: &str) -> Option<Self> {
        let rest = skip_name(text)?;
        let (standard, rest) = take_offset(rest)?;
        let standard = -standard;
        if rest.is_empty() {
            return Some(Self { standard, summer: None });
        }
        let rest = skip_name(rest)?;
        let (offset, rest) = match take_offset(rest) {
            Some((offset, rest)) => (-offset, rest),
            None => (standard + 3600, rest),
        };
        let mut dates = rest.strip_prefix(',')?.split(',');
        let turns = dates.next().and_then(Turn::parse).zip(dates.next().and_then(Turn::parse));
        let summer = turns.map(|(starts, ends)| Summer { offset, starts, ends });
        Some(Self { standard, summer })
    }

    fn offset(&self, seconds: i64) -> i64 {
        let Some(summer) = &self.summer else { return self.standard };
        let year = Moment::of(seconds + self.standard).year;
        let starts = summer.starts.instant(year) - self.standard;
        let ends = summer.ends.instant(year) - summer.offset;
        let inside = if starts < ends {
            (starts..ends).contains(&seconds)
        } else {
            // No hemisfério sul o horário de verão atravessa o ano-novo.
            seconds >= starts || seconds < ends
        };
        if inside { summer.offset } else { self.standard }
    }
}

impl Turn {
    fn parse(text: &str) -> Option<Self> {
        let (date, at) = match text.split_once('/') {
            Some((date, at)) => {
                let (at, rest) = take_offset(at)?;
                rest.is_empty().then_some((date, at))?
            }
            None => (text, 7200),
        };
        let mut parts = date.strip_prefix('M')?.splitn(3, '.').map(str::parse::<i64>);
        let (month, week, weekday) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
        let valid =
            (1..=12).contains(&month) && (1..=5).contains(&week) && (0..=6).contains(&weekday);
        valid.then_some(Self { month, week, weekday, at })
    }

    /// Em segundos desde a época, na hora do próprio lugar.
    fn instant(&self, year: i64) -> i64 {
        let first = days_from_civil(year, self.month, 1);
        // 1970-01-01 foi uma quinta-feira.
        let first_weekday = (first + 4).rem_euclid(7);
        let mut day = first + (self.weekday - first_weekday).rem_euclid(7) + (self.week - 1) * 7;
        let (next_year, next_month) = if self.month == 12 { (year + 1, 1) } else { (year, self.month + 1) };
        if day >= days_from_civil(next_year, next_month, 1) {
            day -= 7;
        }
        day * DAY + self.at
    }
}

/// Pula o nome de um fuso: letras, ou qualquer coisa entre `<` e `>`.
fn skip_name(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix('<') {
        return rest.split_once('>').map(|(_, rest)| rest);
    }
    let rest = text.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    (text.len() - rest.len() >= 3).then_some(rest)
}

/// Lê `[+-]h[h][:mm[:ss]]` e devolve os segundos e o que sobra.
fn take_offset(text: &str) -> Option<(i64, &str)> {
    let (sign, body) = match text.strip_prefix('-') {
        Some(body) => (-1, body),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = body.find(|c: char| !(c.is_ascii_digit() || c == ':')).unwrap_or(body.len());
    let (number, rest) = body.split_at(end);
    if number.is_empty() {
        return None;
    }
    let mut seconds = 0;
    for (part, unit) in number.splitn(3, ':').zip([3600, 60, 1]) {
        seconds += part.parse::<i64>().ok()? * unit;
    }
    Some((sign * seconds, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(text: &str) -> i64 {
        millis_of_iso(text).unwrap() / 1000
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
    }

    #[test]
    fn as_regras_de_fim_de_arquivo() {
        let sao_paulo = Rule::parse("<-03>3").unwrap();
        assert_eq!(sao_paulo.offset(utc("2026-12-01T21:11:43Z")), -3 * 3600);
        assert_eq!(Rule::parse("UTC0").unwrap().offset(0), 0);
        assert_eq!(Rule::parse("<+0530>-5:30").unwrap().offset(0), 5 * 3600 + 1800);

        // Nova York: de março (2º domingo, 2h) a novembro (1º domingo, 2h).
        let ny = Rule::parse("EST5EDT,M3.2.0,M11.1.0").unwrap();
        for (quando, horas) in [
            ("2026-03-08T06:59:59Z", -5),
            ("2026-03-08T07:00:00Z", -4),
            ("2026-11-01T05:59:59Z", -4),
            ("2026-11-01T06:00:00Z", -5),
            ("2026-01-15T12:00:00Z", -5),
            ("2026-07-15T12:00:00Z", -4),
        ] {
            assert_eq!(ny.offset(utc(quando)), horas * 3600, "Nova York em {quando}");
        }

        // Lisboa: último domingo de março e de outubro, à 1h.
        let lisboa = Rule::parse("WET0WEST,M3.5.0/1,M10.5.0").unwrap();
        for (quando, horas) in [
            ("2026-03-29T00:59:59Z", 0),
            ("2026-03-29T01:00:00Z", 1),
            ("2026-10-25T00:59:59Z", 1),
            ("2026-10-25T01:00:00Z", 0),
        ] {
            assert_eq!(lisboa.offset(utc(quando)), horas * 3600, "Lisboa em {quando}");
        }

        // Hemisfério sul: o verão atravessa o ano-novo.
        let sydney = Rule::parse("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        for (quando, horas) in
            [("2026-01-01T00:00:00Z", 11), ("2026-06-01T00:00:00Z", 10), ("2026-12-31T23:00:00Z", 11)]
        {
            assert_eq!(sydney.offset(utc(quando)), horas * 3600, "Sydney em {quando}");
        }
    }

    #[test]
    fn regra_estranha_nao_derruba() {
        for ruim in ["", "3", "<-03", "AB3", "EST5EDT", "EST"] {
            assert!(Rule::parse(ruim).is_none(), "{ruim:?}");
        }
        // Forma de data que não se lê: fica a diferença de sempre.
        for rara in ["EST5EDT,J60,J300", "EST5EDT,", "EST5EDT,M3.2.0"] {
            assert_eq!(Rule::parse(rara).unwrap().offset(utc("2026-07-15T12:00:00Z")), -5 * 3600, "{rara}");
        }
        assert!(Turn::parse("M13.1.0").is_none() && Turn::parse("M3.6.0").is_none());
    }

    /// Um arquivo TZif montado à mão, com a versão 1 vazia e a 2 com uma mudança e a regra no fim.
    fn arquivo(version: u8) -> Vec<u8> {
        let header = |version: u8, counts: [u32; 6]| {
            let mut bytes = b"TZif".to_vec();
            bytes.push(version);
            bytes.extend([0; 15]);
            for count in counts {
                bytes.extend(count.to_be_bytes());
            }
            bytes
        };
        let kinds = |bytes: &mut Vec<u8>| {
            for offset in [-10_800_i32, -7200] {
                bytes.extend(offset.to_be_bytes());
                bytes.extend([0, 0]);
            }
            bytes.extend(b"BRT\0");
        };
        let mut bytes = header(version, [0, 0, 0, 1, 2, 4]);
        bytes.extend(1_000_i32.to_be_bytes());
        bytes.push(1);
        kinds(&mut bytes);
        if version >= b'2' {
            bytes.extend(header(version, [0, 0, 0, 1, 2, 4]));
            bytes.extend(2_000_i64.to_be_bytes());
            bytes.push(1);
            kinds(&mut bytes);
            bytes.extend(b"\n<-03>3\n");
        }
        bytes
    }

    #[test]
    fn le_o_arquivo_de_fuso_nas_duas_versoes() {
        let novo = Zone::parse(&arquivo(b'2')).unwrap();
        assert_eq!(novo.changes, [(2_000, -7200)], "vale o bloco de 64 bits");
        assert_eq!((novo.offset(0), novo.offset(1_999)), (-10_800, -10_800));
        assert_eq!(novo.offset(2_000), -10_800, "depois da última mudança vale a regra do fim");
        let velho = Zone::parse(&arquivo(0)).unwrap();
        assert_eq!((velho.offset(999), velho.offset(1_000)), (-10_800, -7200));
    }

    /// Arquivo estragado, cortado em qualquer ponto, vira UTC. Nunca um pânico.
    #[test]
    fn arquivo_estragado_nao_derruba() {
        let inteiro = arquivo(b'2');
        for fim in 0..inteiro.len() {
            let _ = Zone::parse(&inteiro[..fim]);
        }
        for posicao in 0..inteiro.len() {
            let mut torto = inteiro.clone();
            torto[posicao] = 0xff;
            let _ = Zone::parse(&torto).map(|zone| zone.offset(1_796_159_503));
        }
        assert!(Zone::parse(b"").is_none());
    }

    /// Nesta máquina, contra o `date` do sistema, em instantes dos dois lados do ano.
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
