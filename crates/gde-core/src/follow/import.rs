//! O que o jogador colou na "Minha build": o XML do PoB2, o código dele ou um link de uma lista fechada de sites.
//!
//! Porte do `import-input.cjs` do `upstream` (MIT), com os sites que guardam o **código do PoB2** e o devolvem num
//! endereço "raw" (um pedido, no clique do jogador, que traz um texto) e o planner do Maxroll (o JSON público dele, direto
//! ou pela página do guia: [`super::maxroll`]). Ficam de fora o personagem do poe.ninja e as páginas do Mobalytics, que o
//! `upstream` lê por uma janela de navegador escondida (`docs/PLANO_FUNCOES_UPSTREAM.md`, "Fica de fora"). Os hosts estão
//! em `docs/PRIVACIDADE.md`.

use super::SourceKind;
use crate::pob::build_data::{decode_pob_code, CodeError};

/// O maior texto colado que se aceita.
pub const MAX_INPUT_CHARS: usize = 4 * 1024 * 1024;
/// Menos que isso não é código do PoB2 (o menor tem centenas de caracteres).
const MIN_POB_CODE_CHARS: usize = 64;
const MAX_SEGMENT_CHARS: usize = 100;

/// Os sites que a importação pode chamar, sem o `www.`.
pub const HOSTS: [&str; 6] = ["pobb.in", "poe.ninja", "poe2db.tw", "pastebin.com", "rentry.co", "maxroll.gg"];

/// Um link de código do PoB2 já reconhecido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub kind: SourceKind,
    /// O host que o pedido pode chamar (e para onde pode ser redirecionado).
    pub host: &'static str,
    /// Onde está o código.
    pub raw_url: String,
    /// O link que fica guardado na build, para o jogador abrir.
    pub url: String,
}

/// O que o jogador colou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// O XML de uma build.
    PobXml(String),
    /// O código do PoB2, sem espaços.
    PobCode(String),
    /// Um link de site de código do PoB2.
    Link(Link),
    /// Um planner do Maxroll, ou um guia dele (que diz qual planner usa).
    Planner(PlannerLink),
}

/// Um planner do Maxroll já reconhecido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerLink {
    /// O id do planner; `None` num guia, que precisa ser lido para saber o planner.
    pub id: Option<String>,
    /// O link que fica guardado na build (o do planner, ou o do guia).
    pub url: String,
}

/// Os links do Maxroll que não são código do PoB2: o planner e o guia.
fn planner_route(host: &str, seg: &[String]) -> Option<PlannerLink> {
    let at = |i: usize| seg.get(i).map(String::as_str).unwrap_or("");
    let planner = |id: &str| PlannerLink { id: Some(id.to_owned()), url: format!("https://maxroll.gg/poe2/planner/{id}") };
    match host {
        "maxroll.gg" if at(0) == "poe2" && at(1) == "planner" && valid_id(at(2)) && seg.len() == 3 => Some(planner(at(2))),
        "maxroll.gg" if at(0) == "poe2" && at(1) == "build-guides" && seg.len() >= 3 && seg[2..].iter().all(|s| valid_id(s)) => {
            Some(PlannerLink { id: None, url: format!("https://maxroll.gg/poe2/build-guides/{}", seg[2..].join("/")) })
        }
        "planners.maxroll.gg" if at(0) == "profiles" && at(1) == "poe2" && valid_id(at(2)) && seg.len() == 3 => {
            Some(planner(at(2)))
        }
        _ => None,
    }
}

/// Por que o texto colado não serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    Empty,
    /// Um link de um site fora da lista, ou de uma página que não guarda código.
    Unsupported,
    /// Parece código, mas não é.
    Invalid,
}

fn is_code_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '_' | '=' | '-')
}

fn valid_id(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Um link aceito: `https://` (ou `http://`, que vira https), sem usuário, senha ou porta. Devolve o host sem `www.` e as
/// partes do caminho.
fn parse_url(text: &str) -> Option<(String, Vec<String>)> {
    let lower = text.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        &text[text.len() - rest.len()..]
    } else if lower.contains("://") || lower.starts_with("javascript:") || lower.starts_with("data:") {
        return None;
    } else {
        text
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains(['@', ':', '\\']) {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    // Sem esquema, só passa o que tem cara de domínio (`pobb.in/abc`).
    if !host.contains('.') || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    let path = &rest[end..];
    let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
    let mut segments = Vec::new();
    for raw in path.split('/').filter(|s| !s.is_empty()) {
        let segment = percent_decode(raw)?;
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.chars().count() > MAX_SEGMENT_CHARS
            || segment.chars().any(|c| c == '/' || c == '\\' || c.is_control())
        {
            return None;
        }
        segments.push(segment);
    }
    Some((host, segments))
}

fn percent_decode(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = raw.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn link(kind: SourceKind, host: &'static str, raw_url: String, url: String) -> Option<Link> {
    Some(Link { kind, host, raw_url, url })
}

fn route(host: &str, seg: &[String]) -> Option<Link> {
    let at = |i: usize| seg.get(i).map(String::as_str).unwrap_or("");
    match host {
        "pobb.in" => {
            let (id, tail) = if at(0) == "pob" { (at(1), &seg[2.min(seg.len())..]) } else { (at(0), &seg[1.min(seg.len())..]) };
            let tail_ok = tail.is_empty() || (tail.len() == 1 && tail[0] == "raw");
            (valid_id(id) && tail_ok).then_some(())?;
            link(SourceKind::Pobbin, "pobb.in", format!("https://pobb.in/{id}/raw"), format!("https://pobb.in/{id}"))
        }
        "poe.ninja" => {
            // Só o código salvo no poe.ninja; o personagem (`/profile/...`) fica de fora.
            (at(0) == "poe2" && at(1) == "pob").then_some(())?;
            let id = if at(2) == "raw" { at(3) } else { at(2) };
            valid_id(id).then_some(())?;
            link(
                SourceKind::Ninja,
                "poe.ninja",
                format!("https://poe.ninja/poe2/pob/raw/{id}"),
                format!("https://poe.ninja/poe2/pob/{id}"),
            )
        }
        "maxroll.gg" => {
            (at(0) == "poe2").then_some(())?;
            let id = if at(1) == "api" && at(2) == "pob" {
                at(3)
            } else if at(1) == "pob" {
                at(2)
            } else {
                return None;
            };
            valid_id(id).then_some(())?;
            link(
                SourceKind::Maxroll,
                "maxroll.gg",
                format!("https://maxroll.gg/poe2/api/pob/{id}"),
                format!("https://maxroll.gg/poe2/pob/{id}"),
            )
        }
        "poe2db.tw" => {
            let pos = seg.iter().position(|s| s == "pob")?;
            let id = at(pos + 1);
            valid_id(id).then_some(())?;
            link(SourceKind::Paste, "poe2db.tw", format!("https://poe2db.tw/pob/{id}/raw"), format!("https://poe2db.tw/pob/{id}"))
        }
        "pastebin.com" => {
            let raw = at(0) == "raw";
            let id = if raw { at(1) } else { at(0) };
            (valid_id(id) && seg.len() <= if raw { 2 } else { 1 }).then_some(())?;
            link(SourceKind::Paste, "pastebin.com", format!("https://pastebin.com/raw/{id}"), format!("https://pastebin.com/{id}"))
        }
        "rentry.co" => {
            let id = at(0);
            (valid_id(id) && seg.len() <= 2 && (seg.len() < 2 || at(1) == "raw")).then_some(())?;
            link(SourceKind::Paste, "rentry.co", format!("https://rentry.co/{id}/raw"), format!("https://rentry.co/{id}"))
        }
        _ => None,
    }
}

/// O que o texto colado é.
pub fn classify_input(input: &str) -> Result<Input, InputError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(InputError::Empty);
    }
    if text.chars().count() > MAX_INPUT_CHARS {
        return Err(InputError::Invalid);
    }
    let lower_head: String = text.chars().take(20).collect::<String>().to_ascii_lowercase();
    if lower_head.starts_with("<?xml") || lower_head.starts_with("<pathofbuilding") {
        return Ok(Input::PobXml(text.to_owned()));
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let looks_like_code = compact.chars().all(is_code_char);
    if compact.len() >= MIN_POB_CODE_CHARS && looks_like_code {
        return Ok(Input::PobCode(compact));
    }
    let Some((host, segments)) = parse_url(text) else {
        return Err(if looks_like_code { InputError::Invalid } else { InputError::Unsupported });
    };
    if let Some(planner) = planner_route(&host, &segments) {
        return Ok(Input::Planner(planner));
    }
    HOSTS
        .iter()
        .find(|known| **known == host)
        .and_then(|known| route(known, &segments))
        .map(Input::Link)
        .ok_or(InputError::Unsupported)
}

/// O XML da build no texto que um site devolveu (ou que o jogador colou): o próprio XML ou o código do PoB2.
pub fn xml_of_text(text: &str) -> Result<String, CodeError> {
    let text = text.trim();
    if text.starts_with('<') {
        Ok(text.to_owned())
    } else {
        decode_pob_code(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(input: &str) -> Option<String> {
        match classify_input(input) {
            Ok(Input::Link(link)) => Some(link.raw_url),
            _ => None,
        }
    }

    #[test]
    fn links_dos_sites_de_codigo() {
        assert_eq!(raw("https://pobb.in/AbC_1-x"), Some("https://pobb.in/AbC_1-x/raw".into()));
        assert_eq!(raw("pobb.in/AbC/raw"), Some("https://pobb.in/AbC/raw".into()), "sem esquema");
        assert_eq!(raw("http://www.pobb.in/pob/AbC"), Some("https://pobb.in/AbC/raw".into()), "http vira https");
        assert_eq!(raw("https://poe.ninja/poe2/pob/xyz"), Some("https://poe.ninja/poe2/pob/raw/xyz".into()));
        assert_eq!(raw("https://maxroll.gg/poe2/pob/q1"), Some("https://maxroll.gg/poe2/api/pob/q1".into()));
        assert_eq!(raw("https://poe2db.tw/us/pob/k9"), Some("https://poe2db.tw/pob/k9/raw".into()));
        assert_eq!(raw("https://pastebin.com/raw/Zz9"), Some("https://pastebin.com/raw/Zz9".into()));
        assert_eq!(raw("https://rentry.co/minha-build"), Some("https://rentry.co/minha-build/raw".into()));
        let Ok(Input::Link(link)) = classify_input("https://pobb.in/abc?x=1#y") else { panic!() };
        assert_eq!((link.kind, link.host, link.url.as_str()), (SourceKind::Pobbin, "pobb.in", "https://pobb.in/abc"));
    }

    #[test]
    fn recusa_o_que_fica_de_fora() {
        let unsupported = Err(InputError::Unsupported);
        assert_eq!(classify_input("https://poe.ninja/poe2/profile/conta/liga/character/nome"), unsupported, "personagem");
        assert_eq!(classify_input("https://mobalytics.gg/poe-2/builds/x"), unsupported);
        assert_eq!(classify_input("https://maxroll.gg/poe2/planner/a/b"), unsupported);
        assert_eq!(classify_input("https://pobb.in.evil.example/abc"), unsupported, "host parecido");
        assert_eq!(classify_input("https://user@pobb.in/abc"), unsupported, "com usuário");
        assert_eq!(classify_input("https://pobb.in:8443/abc"), unsupported, "com porta");
        assert_eq!(classify_input("ftp://pobb.in/abc"), unsupported);
        assert_eq!(classify_input("https://pobb.in/../etc"), unsupported);
        assert_eq!(classify_input("https://pobb.in/a/b/c"), unsupported);
        assert_eq!(classify_input("minha build!"), unsupported);
        assert_eq!(classify_input("minha build"), Err(InputError::Invalid), "só letras: parece código curto");
        assert_eq!(classify_input("   "), Err(InputError::Empty));
        assert_eq!(classify_input("abc123"), Err(InputError::Invalid), "curto demais para ser código");
    }

    #[test]
    fn planner_e_guia_do_maxroll() {
        let planner = |id: Option<&str>, url: &str| Ok(Input::Planner(PlannerLink { id: id.map(str::to_owned), url: url.into() }));
        let site = "https://maxroll.gg/poe2/planner/z7coxn0y";
        assert_eq!(classify_input(site), planner(Some("z7coxn0y"), site));
        assert_eq!(classify_input("https://planners.maxroll.gg/profiles/poe2/z7coxn0y"), planner(Some("z7coxn0y"), site));
        assert_eq!(
            classify_input("https://maxroll.gg/poe2/build-guides/grim-pillars-oracle?x=1"),
            planner(None, "https://maxroll.gg/poe2/build-guides/grim-pillars-oracle")
        );
        assert_eq!(classify_input("https://planners.maxroll.gg/profiles/poe1/x"), Err(InputError::Unsupported));
        assert!(matches!(classify_input("https://maxroll.gg/poe2/pob/q1"), Ok(Input::Link(_))), "o código continua código");
    }

    #[test]
    fn codigo_e_xml() {
        let code = "eNrtfQ".repeat(20);
        assert_eq!(classify_input(&format!(" {code}\n ")), Ok(Input::PobCode(code.clone())));
        let xml = "<PathOfBuilding2><Build/></PathOfBuilding2>";
        assert_eq!(classify_input(xml), Ok(Input::PobXml(xml.into())));
        assert_eq!(classify_input("<?xml version=\"1.0\"?><x/>"), Ok(Input::PobXml("<?xml version=\"1.0\"?><x/>".into())));
        assert_eq!(xml_of_text(&format!("  {xml}")), Ok(xml.to_owned()));
        assert!(xml_of_text("lixo!").is_err());
    }
}
