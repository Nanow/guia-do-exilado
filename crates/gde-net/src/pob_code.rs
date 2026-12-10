//! O código do PoB2 guardado num site de código (pobb.in, poe.ninja, poe2db, pastebin, rentry, maxroll) e o planner do
//! Maxroll (a página do guia e o JSON do planner): o "Importar" da "Minha build" com um link.
//!
//! Um `GET` no clique do jogador, no endereço "raw" que o `gde_core::follow::import` montou, sem cookie nem login. O
//! que volta é texto (o código ou o XML), de no máximo 5 MB. Redirecionamento só para o **mesmo** host do pedido, e
//! no máximo três: um `Location` para outro site seria um pedido que ninguém conferiu. Os hosts estão em
//! `docs/PRIVACIDADE.md`.

use std::time::Duration;

use crate::error::{NetError, NetErrorKind};
use crate::http::{host_allowed, host_of, Request, Transport, Ureq};
use crate::trade::user_agent;

/// Os sites de código do PoB2 (o `HOSTS` do `gde_core::follow::import`, com o `www.` que eles também usam) e o do planner
/// do Maxroll.
pub const ALLOWED_HOSTS: &[&str] = &[
    "pobb.in",
    "www.pobb.in",
    "poe.ninja",
    "poe2db.tw",
    "pastebin.com",
    "rentry.co",
    "maxroll.gg",
    // O JSON do planner (`gde_core::follow::maxroll::PLANNER_HOST`).
    "planners.maxroll.gg",
];

/// O maior texto aceito (o mesmo limite do arquivo da build seguida).
pub const LIMIT: usize = 5 * 1024 * 1024;
const REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(20);

/// Traz o texto do endereço, pela rede de verdade.
pub fn fetch(url: &str) -> Result<String, NetError> {
    fetch_with(&Ureq::new(&user_agent(env!("CARGO_PKG_VERSION")), TIMEOUT), url)
}

/// Traz o texto do endereço por este transporte (os testes trocam a rede por respostas escritas à mão).
pub fn fetch_with(transport: &dyn Transport, url: &str) -> Result<String, NetError> {
    let Some(host) = host_of(url).filter(|_| host_allowed(url, ALLOWED_HOSTS)).map(str::to_owned) else {
        return Err(NetError::new(NetErrorKind::HostNotAllowed));
    };
    let mut url = url.to_owned();
    for _ in 0..=REDIRECTS {
        let mut request = Request::get(url.as_str());
        request.accept = "text/plain, application/xml, */*";
        let reply = transport.send(&request)?;
        match reply.status {
            200 => {
                if reply.body.len() > LIMIT {
                    return Err(NetError::new(NetErrorKind::Parse));
                }
                return String::from_utf8(reply.body).map_err(|_| NetError::new(NetErrorKind::Parse));
            }
            301 | 302 | 303 | 307 | 308 => {
                let location = reply.header("location").unwrap_or_default();
                let next = if location.starts_with('/') && !location.starts_with("//") {
                    format!("https://{host}{location}")
                } else {
                    location.to_owned()
                };
                if host_of(&next) != Some(host.as_str()) {
                    return Err(NetError::new(NetErrorKind::HostNotAllowed));
                }
                url = next;
            }
            403 => return Err(NetError::new(NetErrorKind::Forbidden)),
            429 => return Err(NetError::new(NetErrorKind::RateLimited)),
            status => return Err(NetError::new(NetErrorKind::Status(status))),
        }
    }
    Err(NetError::new(NetErrorKind::Status(310)))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::http::Reply;

    /// Respostas escritas à mão, na ordem; guarda os endereços pedidos.
    struct Script {
        replies: Mutex<Vec<Reply>>,
        asked: Mutex<Vec<String>>,
    }

    impl Script {
        fn new(replies: Vec<Reply>) -> Self {
            Self { replies: Mutex::new(replies), asked: Mutex::new(Vec::new()) }
        }
    }

    impl Transport for Script {
        fn send(&self, request: &Request) -> Result<Reply, NetError> {
            self.asked.lock().unwrap().push(request.url.clone());
            let mut replies = self.replies.lock().unwrap();
            if replies.is_empty() {
                return Err(NetError::new(NetErrorKind::Offline));
            }
            Ok(replies.remove(0))
        }
    }

    fn ok(body: &str) -> Reply {
        Reply { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() }
    }

    fn go(location: &str) -> Reply {
        Reply { status: 302, headers: vec![("location".into(), location.into())], body: Vec::new() }
    }

    #[test]
    fn traz_o_texto_e_segue_so_o_mesmo_host() {
        let rede = Script::new(vec![go("/raw/abc"), ok("eNrtWV1v")]);
        assert_eq!(fetch_with(&rede, "https://pobb.in/abc/raw").as_deref(), Ok("eNrtWV1v"));
        assert_eq!(*rede.asked.lock().unwrap(), ["https://pobb.in/abc/raw", "https://pobb.in/raw/abc"]);

        let fora = Script::new(vec![go("https://evil.example/x")]);
        assert_eq!(fetch_with(&fora, "https://pobb.in/abc/raw").unwrap_err().kind, NetErrorKind::HostNotAllowed);
    }

    #[test]
    fn recusa_host_de_fora_e_resposta_ruim() {
        let rede = Script::new(Vec::new());
        assert_eq!(fetch_with(&rede, "https://example.com/x").unwrap_err().kind, NetErrorKind::HostNotAllowed);
        assert_eq!(fetch_with(&rede, "http://pobb.in/x").unwrap_err().kind, NetErrorKind::HostNotAllowed);
        assert!(rede.asked.lock().unwrap().is_empty(), "nenhum pedido saiu");
        let falta = Script::new(vec![Reply { status: 404, ..Reply::default() }]);
        assert_eq!(fetch_with(&falta, "https://pobb.in/x/raw").unwrap_err().kind, NetErrorKind::Status(404));
        let grande = Script::new(vec![Reply { status: 200, headers: Vec::new(), body: vec![b'a'; LIMIT + 1] }]);
        assert_eq!(fetch_with(&grande, "https://pobb.in/x/raw").unwrap_err().kind, NetErrorKind::Parse);
        let voltas = Script::new(vec![go("/a"), go("/b"), go("/c"), go("/d"), go("/e")]);
        assert!(fetch_with(&voltas, "https://pobb.in/x/raw").is_err(), "redirecionamento sem fim para");
    }
}
