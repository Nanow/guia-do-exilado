//! O que todos os importadores usam: as pastas, a rede, o HTML do poe2db e a gravação do JSON.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

pub type Erro = Box<dyn std::error::Error>;
pub type Resultado<T> = Result<T, Erro>;

// ─────────────────────────────── pastas ───────────────────────────────

/// Onde ler e onde gravar. Sem `--saida`, os dois são o `assets/` do repositório.
#[derive(Debug)]
pub struct Pastas {
    assets: PathBuf,
    saida: PathBuf,
}

impl Pastas {
    /// Acha o `assets/` subindo a partir da pasta atual: o comando roda de qualquer lugar dentro do repositório. Nenhum
    /// caminho é guardado no executável.
    pub fn achar(saida: Option<PathBuf>) -> Resultado<Self> {
        let mut pasta = std::env::current_dir()?;
        loop {
            if pasta.join("assets/data/guide.json").is_file() {
                break;
            }
            if !pasta.pop() {
                let erro = "rode de dentro do repositório: não achei assets/data/guide.json subindo a partir daqui";
                return Err(erro.into());
            }
        }
        let assets = pasta.join("assets");
        Ok(Self { saida: saida.unwrap_or_else(|| assets.clone()), assets })
    }

    #[cfg(test)]
    pub fn em(assets: PathBuf, saida: PathBuf) -> Self {
        Self { assets, saida }
    }

    /// O arquivo para ler: o da `--saida`, se um comando anterior já o gravou lá, senão o de `assets/`. Assim dá para
    /// encadear comandos numa pasta de teste sem tocar nos dados de verdade.
    pub fn ler(&self, relativo: &str) -> PathBuf {
        let na_saida = self.saida.join(relativo);
        if na_saida.exists() {
            na_saida
        } else {
            self.assets.join(relativo)
        }
    }

    /// O arquivo para gravar (a pasta é criada na hora de gravar).
    pub fn gravar(&self, relativo: &str) -> PathBuf {
        self.saida.join(relativo)
    }
}

// ─────────────────────────────── rede ───────────────────────────────

/// O mesmo `User-Agent` dos scripts antigos: diz o que é e de onde vem.
const USER_AGENT: &str = "Mozilla/5.0 (compatible; guia-do-exilado-import; +https://github.com/Nanow/guia-do-exilado)";
/// As páginas do poe2db passam de 400 KB; as listas do poe.ninja, de 1 MB. Folga grande, mas com teto.
const LIMITE_DO_CORPO: u64 = 64 * 1024 * 1024;
/// O tempo de um pedido inteiro, do envio ao fim do corpo. Eram 60 s até 26/12/2026, quando a página das gemas de
/// suporte do poe2db (`/us/Support_Gems`) já tinha 3,8 MB e levava de 30 s a mais de um minuto para chegar: o comando
/// `nomes` parava nela com "timeout: global", duas vezes seguidas.
const TEMPO_DO_PEDIDO: Duration = Duration::from_secs(180);

/// Um pedido por vez, bloqueante, como o `gde-net`. Quem chama faz a pausa entre pedidos (`pausa`).
#[derive(Debug)]
pub struct Http {
    agente: ureq::Agent,
}

impl Http {
    pub fn new() -> Self {
        let agente = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            .timeout_global(Some(TEMPO_DO_PEDIDO))
            // Página que não existe (404) é resposta normal aqui: quem chama decide.
            .http_status_as_error(false)
            .build()
            .new_agent();
        Self { agente }
    }

    fn pedir(&self, url: &str) -> Resultado<Option<ureq::Body>> {
        let resposta = self.agente.get(url).call()?;
        if !resposta.status().is_success() {
            return Ok(None);
        }
        Ok(Some(resposta.into_body()))
    }

    /// O corpo como texto, ou `None` quando o site responde com erro (a página não existe).
    pub fn texto(&self, url: &str) -> Resultado<Option<String>> {
        match self.pedir(url)? {
            Some(mut corpo) => Ok(Some(corpo.with_config().limit(LIMITE_DO_CORPO).read_to_string()?)),
            None => Ok(None),
        }
    }

    /// O corpo em bytes; resposta de erro vira erro.
    pub fn bytes(&self, url: &str) -> Resultado<Vec<u8>> {
        match self.pedir(url)? {
            Some(mut corpo) => Ok(corpo.with_config().limit(LIMITE_DO_CORPO).read_to_vec()?),
            None => Err(format!("{url}: o site respondeu com erro").into()),
        }
    }

    /// O corpo lido como JSON; resposta de erro vira erro.
    pub fn json(&self, url: &str) -> Resultado<Value> {
        let texto = self.texto(url)?.ok_or_else(|| format!("{url}: o site respondeu com erro"))?;
        Ok(serde_json::from_str(&texto)?)
    }
}

/// Pausa entre pedidos, para não sobrecarregar os sites (os mesmos tempos dos scripts antigos).
pub fn pausa(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

// ─────────────────────────────── HTML e endereços ───────────────────────────────

/// Troca as entidades HTML que aparecem nos nomes do poe2db (`&amp;`, `&#39;`...) e tira os espaços das pontas.
pub fn decodificar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto.find(';').filter(|&f| f <= 10);
        let trocado = fim.and_then(|f| entidade(&resto[1..f]).map(|c| (c, f)));
        match trocado {
            Some((c, f)) => {
                saida.push(c);
                resto = &resto[f + 1..];
            }
            None => {
                saida.push('&');
                resto = &resto[1..];
            }
        }
    }
    saida.push_str(resto);
    saida.trim().to_owned()
}

fn entidade(nome: &str) -> Option<char> {
    match nome {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let numero = nome.strip_prefix('#')?;
            let codigo = match numero.strip_prefix(['x', 'X']) {
                Some(hexa) => u32::from_str_radix(hexa, 16).ok()?,
                None => numero.parse().ok()?,
            };
            char::from_u32(codigo)
        }
    }
}

/// O texto de um pedaço de HTML: `<br>` vira quebra de linha, as marcas viram espaço, as entidades são trocadas e os
/// espaços repetidos viram um só.
pub fn texto_do_html(html: &str) -> String {
    let mut saida = String::with_capacity(html.len());
    let mut resto = html;
    while let Some(i) = resto.find('<') {
        saida.push_str(&resto[..i]);
        let Some(f) = resto[i..].find('>') else {
            resto = &resto[i..];
            break;
        };
        let marca = &resto[i + 1..i + f];
        saida.push(if marca.trim_end_matches('/').trim().eq_ignore_ascii_case("br") { '\n' } else { ' ' });
        resto = &resto[i + f + 1..];
    }
    saida.push_str(resto);
    let decodificado = decodificar(&saida);
    decodificado.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// O título de uma página do poe2db (`<title>Luvas - PoE2DB, ...`), já decodificado.
pub fn titulo_do_poe2db(html: &str) -> Option<String> {
    let inicio = html.find("<title>")? + "<title>".len();
    let titulo = &html[inicio..];
    let fim = titulo.find('<').unwrap_or(titulo.len());
    let titulo = &titulo[..fim];
    let corte = titulo.find(" - PoE2DB")?;
    let nome = decodificar(&titulo[..corte]);
    (!nome.is_empty()).then_some(nome)
}

/// O `encodeURIComponent` do JavaScript: deixa letras, números e `-_.!~*'()`; o resto vira `%XX` (UTF-8).
pub fn codificar_url(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for byte in texto.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            saida.push(byte as char);
        } else {
            saida.push_str(&format!("%{byte:02X}"));
        }
    }
    saida
}

/// O `decodeURIComponent`: `%XX` vira o byte; sequência inválida fica como está.
pub fn decodificar_url(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut saida = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hexa = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hexa {
            Some(byte) => {
                saida.push(byte);
                i += 3;
            }
            None => {
                saida.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&saida).into_owned()
}

/// O endereço de uma página do poe2db para um nome: espaço vira `_`, o resto como o `encodeURIComponent`.
pub fn endereco_do_nome(nome: &str) -> String {
    codificar_url(&nome.replace(' ', "_"))
}

/// O nome que um endereço do poe2db representa: `Two_Hand_Swords` → `Two Hand Swords`.
pub fn nome_do_endereco(endereco: &str) -> String {
    decodificar_url(endereco).replace('_', " ").trim().to_owned()
}

// ─────────────────────────────── JSON ───────────────────────────────

pub fn ler_json(caminho: &Path) -> Resultado<Value> {
    let texto = fs::read_to_string(caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    Ok(serde_json::from_str(texto.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", caminho.display()))?)
}

/// Em quantos espaços o JSON é recuado: os arquivos do jogo usam 1 (como o `JSON.stringify(x, null, 1)` dos scripts
/// antigos), o guia usa 2, e os grandes (ícones, augments) vão numa linha só.
#[derive(Clone, Copy, Debug)]
pub enum Recuo {
    Um,
    Dois,
    Compacto,
}

/// O texto que vai para o arquivo. Os recuados terminam com quebra de linha, como os de `assets/` hoje.
pub fn json_em_texto(valor: &Value, recuo: Recuo) -> Resultado<Vec<u8>> {
    let espacos: &[u8] = match recuo {
        Recuo::Compacto => return Ok(serde_json::to_vec(valor)?),
        Recuo::Um => b" ",
        Recuo::Dois => b"  ",
    };
    let mut saida = Vec::new();
    let formato = serde_json::ser::PrettyFormatter::with_indent(espacos);
    let mut serializador = serde_json::Serializer::with_formatter(&mut saida, formato);
    valor.serialize(&mut serializador)?;
    saida.push(b'\n');
    Ok(saida)
}

pub fn gravar_json(caminho: &Path, valor: &Value, recuo: Recuo) -> Resultado<()> {
    if let Some(pasta) = caminho.parent() {
        fs::create_dir_all(pasta)?;
    }
    fs::write(caminho, json_em_texto(valor, recuo)?).map_err(|e| format!("{}: {e}", caminho.display()))?;
    Ok(())
}

/// Um número como o `JSON.stringify` o escreveria: `1`, não `1.0`. `NaN` vira `null`, como lá.
pub fn numero(valor: f64) -> Value {
    const MAIOR_INTEIRO_EXATO: f64 = 9_007_199_254_740_992.0;
    if valor.is_finite() && valor.fract() == 0.0 && valor.abs() <= MAIOR_INTEIRO_EXATO {
        return Value::from(valor as i64);
    }
    serde_json::Number::from_f64(valor).map_or(Value::Null, Value::Number)
}

/// O `parseFloat` do JavaScript: lê o número do começo do texto e ignora o resto; sem número, `NaN`.
pub fn parse_float(texto: &str) -> f64 {
    let texto = texto.trim_start();
    let mut fim = 0;
    let mut viu_ponto = false;
    let mut viu_digito = false;
    for (i, c) in texto.char_indices() {
        match c {
            '0'..='9' => viu_digito = true,
            '.' if !viu_ponto => viu_ponto = true,
            '+' | '-' if i == 0 => {}
            _ => break,
        }
        fim = i + c.len_utf8();
    }
    if !viu_digito {
        return f64::NAN;
    }
    texto[..fim].parse().unwrap_or(f64::NAN)
}

/// A data de hoje (UTC) como `AAAA-MM-DD`, para o campo `generated`.
pub fn hoje() -> String {
    let segundos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (ano, mes, dia) = data_civil(i64::try_from(segundos / 86_400).unwrap_or(0));
    format!("{ano:04}-{mes:02}-{dia:02}")
}

/// Dias desde 1970-01-01 → (ano, mês, dia), pelo algoritmo de Howard Hinnant.
fn data_civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    (ano, u32::try_from(mes).unwrap_or(1), u32::try_from(dia).unwrap_or(1))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entidades_do_poe2db() {
        assert_eq!(decodificar(" Orbe do Caos &amp; Cia &#39;x&#039; &apos;y&apos; &quot;z&quot; "), "Orbe do Caos & Cia 'x' 'y' \"z\"");
        assert_eq!(decodificar("&#x41;&nada; & solto"), "A&nada; & solto");
    }

    #[test]
    fn texto_tira_marcas_e_junta_espacos() {
        assert_eq!(texto_do_html("Reward: <span class='a'><a href=\"x\">Uncut&nbsp;Gem</a></span>  (iLv4)"), "Reward: Uncut Gem (iLv4)");
        assert_eq!(texto_do_html("a<br/>b<BR>c"), "a b c");
    }

    #[test]
    fn titulo_da_pagina() {
        assert_eq!(titulo_do_poe2db("<html><title>Luvas - PoE2DB, Path of Exile Wiki</title>").as_deref(), Some("Luvas"));
        assert_eq!(titulo_do_poe2db("<title>Trança de Hinekora &amp; Cia - PoE2DB").as_deref(), Some("Trança de Hinekora & Cia"));
        assert_eq!(titulo_do_poe2db("<title>Outro site</title>"), None);
    }

    #[test]
    fn enderecos_como_no_javascript() {
        assert_eq!(endereco_do_nome("Hinekora's Lock"), "Hinekora's_Lock");
        assert_eq!(endereco_do_nome("Asinia, the Praetor's Consort"), "Asinia%2C_the_Praetor's_Consort");
        assert_eq!(codificar_url("Ação"), "A%C3%A7%C3%A3o");
        assert_eq!(nome_do_endereco("Uncut_Skill_Gem_%28Level_1%29"), "Uncut Skill Gem (Level 1)");
        assert_eq!(decodificar_url("100%"), "100%");
    }

    #[test]
    fn numeros_como_no_javascript() {
        assert_eq!(numero(1.0).to_string(), "1");
        assert_eq!(numero(1.5).to_string(), "1.5");
        assert_eq!(numero(f64::NAN), Value::Null);
        assert_eq!(parse_float(" 12|x"), 12.0);
        assert_eq!(parse_float("3.5abc"), 3.5);
        assert!(parse_float("").is_nan());
    }

    #[test]
    fn json_recuado_termina_com_quebra_de_linha() {
        let valor = serde_json::json!({"a": [1, {"b": "ç"}], "c": {}});
        let um = String::from_utf8(json_em_texto(&valor, Recuo::Um).unwrap()).unwrap();
        assert_eq!(um, "{\n \"a\": [\n  1,\n  {\n   \"b\": \"ç\"\n  }\n ],\n \"c\": {}\n}\n");
        let compacto = String::from_utf8(json_em_texto(&valor, Recuo::Compacto).unwrap()).unwrap();
        assert_eq!(compacto, "{\"a\":[1,{\"b\":\"ç\"}],\"c\":{}}");
    }

    #[test]
    fn datas() {
        assert_eq!(data_civil(0), (1970, 1, 1));
        assert_eq!(data_civil(20_789), (2026, 12, 2));
        assert_eq!(data_civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn pastas_leem_da_saida_quando_ja_existe() {
        let raiz = std::env::temp_dir().join(format!("gde-importar-pastas-{}", std::process::id()));
        let (assets, saida) = (raiz.join("assets"), raiz.join("saida"));
        fs::create_dir_all(assets.join("data")).unwrap();
        fs::create_dir_all(saida.join("data")).unwrap();
        fs::write(assets.join("data/a.json"), "1").unwrap();
        fs::write(assets.join("data/b.json"), "1").unwrap();
        fs::write(saida.join("data/b.json"), "2").unwrap();
        let pastas = Pastas::em(assets.clone(), saida.clone());
        assert_eq!(pastas.ler("data/a.json"), assets.join("data/a.json"));
        assert_eq!(pastas.ler("data/b.json"), saida.join("data/b.json"));
        assert_eq!(pastas.gravar("data/a.json"), saida.join("data/a.json"));
        fs::remove_dir_all(raiz).unwrap();
    }
}
