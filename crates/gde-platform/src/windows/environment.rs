//! O vídeo no Windows, preparado antes de qualquer thread e de a placa de vídeo ser aberta.
//!
//! **Sem o OpenGL do wgpu.** O iced pede ao wgpu todas as interfaces gráficas, e só para conhecer a do OpenGL o wgpu cria
//! uma janela escondida numa thread que fica parada esperando, sem nunca atender o Windows (`wgpu-hal`, `gles/wgl.rs`).
//! Quando o idioma do teclado troca (Alt+Shift, Win+Espaço), o Windows pede a troca a cada thread do processo que tem
//! janela, e elas se esperam: a da janela escondida nunca responde, e o Guia inteiro para — a janela, a bandeja e o
//! "Sair" dela. Visto em 06/12/2026: todas as threads de janela paradas na mesma mensagem (`WM_INPUTLANGCHANGEREQUEST`).
//!
//! O Guia desenha pelo Vulkan ou pelo DirectX 12, e onde os dois faltam o iced cai para o desenho sem placa de vídeo
//! (tiny-skia): o OpenGL não faz falta. Quem já escolheu (`WGPU_BACKEND` definida, mesmo vazia) fica com a escolha. O
//! processo dos overlays herda a variável do app; um programa que o Guia abre (o navegador) também, e não a lê.

use std::sync::OnceLock;

/// Qual interface gráfica o motor do iced usa (o `iced_wgpu` a lê, no `Backends::from_env`).
const BACKEND: &str = "WGPU_BACKEND";

/// As interfaces que o wgpu já escolheria no Windows, sem o OpenGL.
const WITHOUT_GL: &str = "vulkan,dx12";

/// Se foi o Guia quem escolheu, para o `debug.log`.
static OURS: OnceLock<bool> = OnceLock::new();

/// Tira o OpenGL do wgpu, a não ser que o jogador já tenha escolhido. No Windows, mudar o ambiente com o processo
/// rodando é seguro mesmo com outras threads; aqui ainda não há nenhuma do Guia.
pub fn ensure() {
    let ours = match plan(|name| std::env::var_os(name).is_some()) {
        Some((name, value)) => {
            std::env::set_var(name, value);
            true
        }
        None => false,
    };
    let _ = OURS.set(ours);
}

/// O que foi preparado, para o `debug.log`.
pub fn summary() -> String {
    if OURS.get() == Some(&true) {
        return "vídeo: Vulkan ou DirectX 12, sem o OpenGL do wgpu".into();
    }
    match std::env::var(BACKEND) {
        Ok(value) => format!("vídeo: {BACKEND}={value} (escolha do jogador)"),
        Err(_) => "vídeo: o que o wgpu escolher".into(),
    }
}

/// O que definir, e com que valor. Variável vazia conta como definida: é assim que se desliga uma delas.
fn plan(is_set: impl Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    (!is_set(BACKEND)).then_some((BACKEND, WITHOUT_GL))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Os nomes são os que o wgpu entende (`Backends::from_comma_list`), e nenhum é o do OpenGL (`opengl`, `gles`, `gl`).
    #[test]
    fn sem_escolha_do_jogador_o_wgpu_fica_sem_opengl() {
        assert_eq!(plan(|_| false), Some(("WGPU_BACKEND", "vulkan,dx12")));
    }

    #[test]
    fn a_escolha_do_jogador_fica() {
        assert_eq!(plan(|name| name == "WGPU_BACKEND"), None);
        // O desenho sem placa de vídeo é outra escolha: o wgpu, se for tentado, continua sem OpenGL.
        assert!(plan(|name| name == "ICED_BACKEND").is_some());
    }
}
