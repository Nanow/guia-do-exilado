//! O vídeo no Windows, preparado antes de qualquer thread e de a placa de vídeo ser aberta.
//!
//! **Sem o OpenGL do wgpu.** O iced pede ao wgpu todas as interfaces gráficas, e só para conhecer a do OpenGL o wgpu cria
//! uma janela escondida numa thread que fica parada esperando, sem nunca atender o Windows (`wgpu-hal`, `gles/wgl.rs`).
//! Quando o idioma do teclado troca (Alt+Shift, Win+Espaço), o Windows pede a troca a cada thread do processo que tem
//! janela, e elas se esperam: a da janela escondida nunca responde, e o Guia inteiro para — a janela, a bandeja e o
//! "Sair" dela. Visto em 06/12/2026: todas as threads de janela paradas na mesma mensagem (`WM_INPUTLANGCHANGEREQUEST`).
//!
//! **Só o DirectX 12** (desde 10/12/2026). Pedindo o Vulkan e o DirectX 12, o wgpu abre os dois para escolher: carrega os
//! dois drivers da placa, fica com o Vulkan, e o driver do Vulkan e o compilador de shaders continuam carregados depois de
//! a janela fechar. Medido numa NVIDIA (`docs/OTIMIZACAO.md`, a rodada do Windows): só com o DirectX 12, 30 MB a menos com
//! a janela aberta e 35 MB a menos no processo dos overlays, a janela reabre 60 ms mais rápido, e todos os arquivos do
//! driver saem quando ela fecha. Onde o DirectX 12 falta, o iced cai para o desenho sem placa de vídeo (tiny-skia).
//!
//! Quem já escolheu (`WGPU_BACKEND` definida, mesmo vazia; `vulkan` volta ao Vulkan) fica com a escolha. O processo dos
//! overlays herda a variável do app; um programa que o Guia abre (o navegador) também, e não a lê.

use std::sync::OnceLock;

/// Qual interface gráfica o motor do iced usa (o `iced_wgpu` a lê, no `Backends::from_env`).
const BACKEND: &str = "WGPU_BACKEND";

/// A interface do Guia no Windows: só o DirectX 12, sem o OpenGL e sem o Vulkan.
const ONLY_DX12: &str = "dx12";

/// Se foi o Guia quem escolheu, para o `debug.log`.
static OURS: OnceLock<bool> = OnceLock::new();

/// Deixa o wgpu só com o DirectX 12, a não ser que o jogador já tenha escolhido. No Windows, mudar o ambiente com o processo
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
        return "vídeo: só o DirectX 12, sem o Vulkan e o OpenGL do wgpu".into();
    }
    match std::env::var(BACKEND) {
        Ok(value) => format!("vídeo: {BACKEND}={value} (escolha do jogador)"),
        Err(_) => "vídeo: o que o wgpu escolher".into(),
    }
}

/// O que definir, e com que valor. Variável vazia conta como definida: é assim que se desliga uma delas.
fn plan(is_set: impl Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    (!is_set(BACKEND)).then_some((BACKEND, ONLY_DX12))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O nome é o que o wgpu entende (`Backends::from_comma_list`): nem o do OpenGL (`opengl`, `gles`, `gl`), que trava o
    /// Guia na troca do idioma do teclado, nem o do Vulkan, que deixa o driver dele carregado.
    #[test]
    fn sem_escolha_do_jogador_o_wgpu_fica_so_com_o_directx_12() {
        assert_eq!(plan(|_| false), Some(("WGPU_BACKEND", "dx12")));
    }

    #[test]
    fn a_escolha_do_jogador_fica() {
        assert_eq!(plan(|name| name == "WGPU_BACKEND"), None);
        // O desenho sem placa de vídeo é outra escolha: o wgpu, se for tentado, continua sem OpenGL.
        assert!(plan(|name| name == "ICED_BACKEND").is_some());
    }
}
