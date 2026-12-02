//! A frase de um erro da rede, no idioma da interface.
//!
//! O `gde-net` não escreve texto: o erro diz a chave (`net.err.*`, em `assets/i18n/app/rede.*.lang`) e, quando há,
//! em quantos segundos tentar de novo e a mensagem do próprio site. Toda tela que fala com a rede passa por aqui.

use gde_core::Dictionary;
use gde_net::{NetError, NetErrorKind};

/// A frase do erro: `{n}` vira os segundos de espera, `{code}` o código HTTP e `{site}` a mensagem do site.
pub fn error_text(dict: Dictionary, err: &NetError) -> String {
    let seconds = err.retry.unwrap_or(0).to_string();
    let code = match err.kind {
        NetErrorKind::Status(code) => code.to_string(),
        _ => String::new(),
    };
    let site = match &err.kind {
        NetErrorKind::Site(message) => message.as_str(),
        _ => "",
    };
    dict.tp(err.key(), &[("n", &seconds), ("code", &code), ("site", site)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use gde_core::UiLang;

    /// Toda chave que o `NetError` usa existe nos dois idiomas, e os números entram na frase.
    #[test]
    fn todo_erro_tem_frase_nos_dois_idiomas() {
        let kinds = [
            NetErrorKind::NotReady,
            NetErrorKind::Offline,
            NetErrorKind::HostNotAllowed,
            NetErrorKind::MustWait,
            NetErrorKind::RateLimited,
            NetErrorKind::Forbidden,
            NetErrorKind::Status(503),
            NetErrorKind::Site("Invalid query".into()),
            NetErrorKind::InvalidBatch,
            NetErrorKind::InvalidQuery,
            NetErrorKind::Parse,
            NetErrorKind::Integrity,
        ];
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for kind in &kinds {
                let err = NetError::retry_in(kind.clone(), 7);
                assert!(dict.has(err.key()), "{} em {lang:?}", err.key());
                let text = error_text(dict, &err);
                assert!(!text.contains('{'), "marca sobrando em {text:?}");
            }
            let wait = error_text(dict, &NetError::retry_in(NetErrorKind::MustWait, 12));
            assert!(wait.contains("12"), "{wait}");
            let status = error_text(dict, &NetError::new(NetErrorKind::Status(503)));
            assert!(status.contains("503"), "{status}");
            let site = error_text(dict, &NetError::new(NetErrorKind::Site("Unknown league".into())));
            assert!(site.contains("Unknown league"), "{site}");
        }
    }
}
