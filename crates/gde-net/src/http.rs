//! O transporte HTTP, separado do resto para os testes trocarem a rede por respostas escritas à mão.
//!
//! O [`Transport`] de verdade é o [`Ureq`]: bloqueante, TLS pelo rustls, **sem seguir redirecionamento** (um
//! `Location` para fora da lista fechada de hosts seria um pedido que ninguém conferiu). Quem precisa seguir — o
//! download do atualizador — segue à mão, conferindo cada host.

use std::time::Duration;

use crate::error::{NetError, NetErrorKind};

/// O método do pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

/// Um pedido. O corpo, quando há, é JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub body: Option<Vec<u8>>,
    /// O cabeçalho `Accept` (JSON para o trade e o poe.ninja; o da API do GitHub para o atualizador).
    pub accept: &'static str,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Self { method: Method::Get, url: url.into(), body: None, accept: "application/json" }
    }

    pub fn post(url: impl Into<String>, body: Vec<u8>) -> Self {
        Self { method: Method::Post, url: url.into(), body: Some(body), accept: "application/json" }
    }
}

/// A resposta, inteira na memória (as maiores — as listas do site de trade — têm poucos MB).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    /// Nomes em minúsculas.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    /// O primeiro cabeçalho com este nome (sem diferença de maiúsculas).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Quem leva o pedido. Bloqueante.
pub trait Transport: Send + Sync {
    fn send(&self, request: &Request) -> Result<Reply, NetError>;
}

/// Um transporte que nunca sai da máquina: todo pedido volta como [`NetErrorKind::Offline`]. Para os testes de quem
/// usa a rede (o `App` montado à mão, por exemplo), que não podem fazer pedido de verdade.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNetwork;

impl Transport for NoNetwork {
    fn send(&self, _request: &Request) -> Result<Reply, NetError> {
        Err(NetError::new(NetErrorKind::Offline))
    }
}

/// Maior corpo aceito: as listas de itens e de modificadores do site de trade passam de 1 MB, e um corpo sem fim
/// não pode encher a memória.
const BODY_LIMIT: u64 = 64 * 1024 * 1024;

/// O transporte de verdade, pelo `ureq`.
pub struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    /// `user_agent` é só o nome e a versão do app (`GuiaDoExilado/0.6.0`).
    pub fn new(user_agent: &str, timeout: Duration) -> Self {
        let agent = ureq::Agent::config_builder()
            .user_agent(user_agent)
            .timeout_global(Some(timeout))
            // O código HTTP é nosso para tratar (429, 403, `error.message` do site): não vira erro do ureq.
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .new_agent();
        Self { agent }
    }

    /// O agente, para quem precisa ler o corpo aos pedaços (o download do atualizador).
    pub(crate) fn agent(&self) -> &ureq::Agent {
        &self.agent
    }
}

impl std::fmt::Debug for Ureq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ureq")
    }
}

impl Transport for Ureq {
    fn send(&self, request: &Request) -> Result<Reply, NetError> {
        let response = match (&request.method, &request.body) {
            (Method::Get, _) => self.agent.get(&request.url).header("Accept", request.accept).call(),
            (Method::Post, body) => self
                .agent
                .post(&request.url)
                .header("Accept", request.accept)
                .header("Content-Type", "application/json")
                .send(body.as_deref().unwrap_or_default()),
        }
        .map_err(|_| NetError::new(NetErrorKind::Offline))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.as_str().to_ascii_lowercase(), value.to_str().ok()?.to_owned())))
            .collect();
        let body = response
            .into_body()
            .with_config()
            .limit(BODY_LIMIT)
            .read_to_vec()
            .map_err(|err| match err {
                // Corpo cortado no meio por queda de conexão é rede; o resto (grande demais, gzip quebrado) é corpo.
                ureq::Error::Io(_) | ureq::Error::Timeout(_) => NetError::new(NetErrorKind::Offline),
                _ => NetError::new(NetErrorKind::Parse),
            })?;
        Ok(Reply { status, headers, body })
    }
}

/// O host de um endereço `https://host/...`. `None` para qualquer outra coisa (http, usuário no endereço, porta).
pub fn host_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    // `usuario@host` e `host:porta` não existem nos endereços que o app monta: recusar é o mais simples.
    if host.is_empty() || host.contains(['@', ':', '\\']) {
        return None;
    }
    Some(host)
}

/// O endereço está na lista fechada?
pub fn host_allowed(url: &str, allowed: &[&str]) -> bool {
    host_of(url).is_some_and(|host| allowed.iter().any(|ok| ok.eq_ignore_ascii_case(host)))
}

/// O `encodeURIComponent` do JavaScript: tudo fora de `A-Z a-z 0-9 - _ . ! ~ * ' ( )` vira `%XX` (UTF-8).
pub fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_host_sai_do_endereco() {
        assert_eq!(host_of("https://www.pathofexile.com/api/trade2/data/leagues"), Some("www.pathofexile.com"));
        assert_eq!(host_of("https://poe.ninja?x=1"), Some("poe.ninja"));
        assert_eq!(host_of("https://poe.ninja"), Some("poe.ninja"));
        assert_eq!(host_of("http://poe.ninja/"), None, "só https");
        assert_eq!(host_of("https://poe.ninja@evil.example/"), None);
        assert_eq!(host_of("https://poe.ninja:8080/"), None);
        assert_eq!(host_of("https:///x"), None);
    }

    #[test]
    fn a_lista_fechada_nao_aceita_parecidos() {
        let allowed = ["www.pathofexile.com", "poe.ninja"];
        assert!(host_allowed("https://www.pathofexile.com/api", &allowed));
        assert!(host_allowed("https://POE.NINJA/x", &allowed));
        assert!(!host_allowed("https://poe.ninja.evil.example/x", &allowed));
        assert!(!host_allowed("https://evil.example/poe.ninja", &allowed));
        assert!(!host_allowed("https://pathofexile.com/api", &allowed));
    }

    #[test]
    fn codifica_como_o_encode_uri_component() {
        assert_eq!(encode_component("Runes of Aldur"), "Runes%20of%20Aldur");
        assert_eq!(encode_component("HC Forbidden Rites"), "HC%20Forbidden%20Rites");
        assert_eq!(encode_component("a/b?c&d=e#f"), "a%2Fb%3Fc%26d%3De%23f");
        assert_eq!(encode_component("Ação"), "A%C3%A7%C3%A3o");
        assert_eq!(encode_component("-_.!~*'()"), "-_.!~*'()");
    }

    #[test]
    fn cabecalho_sem_diferenca_de_maiusculas() {
        let reply = Reply { status: 200, headers: vec![("retry-after".into(), "7".into())], body: vec![] };
        assert_eq!(reply.header("Retry-After"), Some("7"));
        assert_eq!(reply.header("x"), None);
    }
}
