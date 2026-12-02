//! Leituras do ambiente que o resto do app não deve fazer sozinho.

use gde_core::UiLang;

/// Idioma do sistema, para a 1ª abertura. Equivale ao `navigator.language` / `app.getLocale()`
/// do app atual: português se o código começar com `pt`, inglês caso contrário.
pub fn system_lang() -> UiLang {
    for chave in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Some(valor) = std::env::var_os(chave) {
            let valor = valor.to_string_lossy();
            let codigo = valor.split([':', '.', '@']).next().unwrap_or("").replace('_', "-");
            if !codigo.is_empty() && codigo != "C" && codigo != "POSIX" {
                return UiLang::from_system_code(&codigo);
            }
        }
    }
    UiLang::En
}

/// O app consegue desminimizar uma janela dele e trazê-la para a frente?
///
/// No Wayland, não: o protocolo não tem o pedido, e as funções da biblioteca de janelas são vazias. Quem
/// precisa mostrar uma janela que está minimizada ou atrás de outra tem de fechá-la e abrir uma nova. A
/// pergunta é a mesma que a biblioteca faz para escolher entre Wayland e X11.
pub fn can_raise_windows() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    !cfg!(target_os = "linux") || !(set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET"))
}

/// Abre um endereço no navegador padrão. Só `https`: nada que venha de fora vira comando, arquivo ou outro
/// programa.
pub fn open_url(url: &str) -> std::io::Result<()> {
    if !is_web_address(url) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "só endereço https"));
    }
    launch(url.as_ref())
}

/// Abre uma pasta no gerenciador de arquivos, criando-a se faltar.
pub fn open_folder(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // Caminho inteiro: um que começasse com `-` viraria opção do programa.
    launch(std::path::absolute(dir)?.as_os_str())
}

/// Entrega um endereço ou um caminho ao programa que o sistema escolher.
#[cfg(target_os = "linux")]
fn launch(target: &std::ffi::OsStr) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut command = Command::new("xdg-open");
    command.arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Os ajustes de vídeo e de memória são do Guia, e não do programa que abre.
    crate::linux::environment::scrub(&mut command);
    let mut child = command.spawn()?;
    // O `xdg-open` volta quando o programa recebeu o pedido. Alguém tem de recolhê-lo, ou sobraria um
    // processo zumbi por clique; e ninguém pode esperar por ele.
    std::thread::Builder::new()
        .name("gde-navegador".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn launch(_: &std::ffi::OsStr) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "entra na Fase 8"))
}

/// É um endereço que pode ir para o navegador? Só `https` com domínio, e sem nada que precise de escape.
fn is_web_address(url: &str) -> bool {
    let safe = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '<' | '>' | '`' | '{' | '}' | '|');
    url.strip_prefix("https://")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphanumeric()) && rest.contains('.'))
        && url.chars().all(safe)
}

/// Versão do app (vem do `Cargo.toml` do pacote que compila).
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nenhum teste abre o navegador: só se confere o que passa e o que não passa.
    #[test]
    fn so_https_vai_para_o_navegador() {
        for sim in ["https://poe2db.tw/us/Vile_Robe", "https://www.poe2wiki.net/index.php?search=a%20b#c"] {
            assert!(is_web_address(sim), "{sim}");
        }
        for nao in [
            "", "http://poe2db.tw", "file:///etc/passwd", "https://", "https:///x.y", "--help",
            "https://a.b/ c", "https://a.b/\n", "javascript:alert(1)", "https://-x.y", "https://a.b/\"x",
            "https://a.b/ç",
        ] {
            assert!(!is_web_address(nao), "{nao}");
            assert!(open_url(nao).is_err(), "{nao}");
        }
    }
}
