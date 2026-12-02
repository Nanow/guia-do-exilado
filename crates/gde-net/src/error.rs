//! O erro da rede. Sem texto: a interface escolhe a frase no dicionário (`net.err.*`), nos dois idiomas.

/// O que deu errado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetErrorKind {
    /// Ainda não implementado (só existe enquanto o contrato não tem corpo).
    NotReady,
    /// Sem conexão (DNS, TLS, tempo esgotado).
    Offline,
    /// Endereço fora da lista fechada de hosts.
    HostNotAllowed,
    /// A espera pelo limite passaria de 1,5 s: o pedido não sai, e o jogador é avisado (`retry` segundos).
    MustWait,
    /// O servidor respondeu 429 (`retry` segundos, do `Retry-After`).
    RateLimited,
    /// O site recusou o acesso (403).
    Forbidden,
    /// Resposta inesperada (código HTTP fora de 2xx, ou corpo que não é JSON).
    Status(u16),
    /// O site devolveu um erro com mensagem própria (`error.message` do JSON). A mensagem é do site, não nossa.
    Site(String),
    /// Lote de anúncios inválido (vazio ou mais de 10 ids).
    InvalidBatch,
    /// Id de consulta ou de anúncio com caractere fora do permitido.
    InvalidQuery,
    /// Corpo que não deu para ler.
    Parse,
    /// Arquivo baixado não confere (tamanho ou SHA-256) — atualizador.
    Integrity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetError {
    pub kind: NetErrorKind,
    /// Em quantos segundos dá para tentar de novo, quando o servidor ou o limite disse.
    pub retry: Option<u64>,
}

impl NetError {
    pub const fn new(kind: NetErrorKind) -> Self {
        Self { kind, retry: None }
    }

    pub const fn retry_in(kind: NetErrorKind, seconds: u64) -> Self {
        Self { kind, retry: Some(seconds) }
    }

    /// A chave do dicionário com a frase deste erro (`net.err.*`, em `assets/i18n/app/rede.*.lang`).
    /// `{n}` na frase é o [`NetError::retry`]; `{site}` é a mensagem do site, para [`NetErrorKind::Site`].
    pub const fn key(&self) -> &'static str {
        match self.kind {
            NetErrorKind::NotReady => "net.err.notReady",
            NetErrorKind::Offline => "net.err.offline",
            NetErrorKind::HostNotAllowed => "net.err.host",
            NetErrorKind::MustWait => "net.err.wait",
            NetErrorKind::RateLimited => "net.err.limit",
            NetErrorKind::Forbidden => "net.err.forbidden",
            NetErrorKind::Status(_) => "net.err.status",
            NetErrorKind::Site(_) => "net.err.site",
            NetErrorKind::InvalidBatch => "net.err.batch",
            NetErrorKind::InvalidQuery => "net.err.query",
            NetErrorKind::Parse => "net.err.parse",
            NetErrorKind::Integrity => "net.err.integrity",
        }
    }
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.key())?;
        if let Some(retry) = self.retry {
            write!(f, " ({retry} s)")?;
        }
        Ok(())
    }
}

impl std::error::Error for NetError {}
