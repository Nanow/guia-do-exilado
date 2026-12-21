//! As janelas: quem está em foco, a classe e o título, achar a do jogo pela classe, o retângulo, o ajuste que impede
//! uma janela do Guia de roubar o foco do jogo e o lugar da janela principal, guardado ao fechar e devolvido ao abrir.
//!
//! As mesmas consultas de leitura que uma barra de tarefas faz (`GetForegroundWindow`, `GetClassNameW`,
//! `GetWindowTextW`, `FindWindowW`, `EnumWindows`): nenhuma abre o processo dono da janela.

use std::ptr;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowPlacement, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetLayeredWindowAttributes, SetWindowLongW, SetWindowPlacement, SetWindowPos, ShowWindow, GWL_EXSTYLE, LWA_ALPHA,
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNOACTIVATE,
    WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

/// Uma janela de primeiro nível. `handle` é o `HWND` como número, para atravessar threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub handle: isize,
    pub class: String,
    pub title: String,
    /// O processo dono da janela (0 quando o Windows não disse).
    pub pid: u32,
}

/// O retângulo de uma janela ou de um monitor, em pixels da área de trabalho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Bounds {
    pub(crate) fn from_rect(rect: &RECT) -> Self {
        Self { x: rect.left, y: rect.top, width: rect.right - rect.left, height: rect.bottom - rect.top }
    }
}

fn hwnd(handle: isize) -> HWND {
    handle as HWND
}

/// A classe da janela (`POEWindowClass`, no jogo). Vazia quando a janela não existe mais.
fn class_of(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: o buffer é local e tem o tamanho informado; o Windows escreve no máximo `len` caracteres nele. Uma janela
    // que já fechou só faz a função devolver 0.
    let len = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    crate::from_wide(&buffer, usize::try_from(len).unwrap_or(0))
}

/// O título da janela.
fn title_of(window: HWND) -> String {
    // SAFETY: só lê o tamanho do título; uma janela inválida devolve 0.
    let wanted = unsafe { GetWindowTextLengthW(window) };
    let size = usize::try_from(wanted).unwrap_or(0).clamp(0, 1024) + 1;
    let mut buffer = vec![0u16; size];
    // SAFETY: o buffer tem `size` posições, o mesmo número informado ao Windows, que escreve no máximo isso (com o zero).
    let len = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), size as i32) };
    crate::from_wide(&buffer, usize::try_from(len).unwrap_or(0))
}

/// O processo dono da janela.
pub(crate) fn pid_of(window: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: `pid` é uma variável local que vive durante a chamada; a função só escreve nela.
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    pid
}

fn info_of(window: HWND) -> Option<WindowInfo> {
    if window.is_null() {
        return None;
    }
    Some(WindowInfo { handle: window as isize, class: class_of(window), title: title_of(window), pid: pid_of(window) })
}

/// Quem está em primeiro plano. `None` quando nenhuma janela tem o foco (a área de trabalho, a tela de bloqueio).
pub fn foreground() -> Option<WindowInfo> {
    // SAFETY: sem argumentos; devolve o `HWND` da janela em foco ou nulo.
    let window = unsafe { GetForegroundWindow() };
    info_of(window)
}

/// Só o `HWND` de quem está em primeiro plano (0 = nenhuma janela), sem ler classe nem título.
///
/// É o que serve fora da thread da interface. Ler o título de uma janela deste processo que é de outra thread faz o
/// Windows esperar a thread dona responder (`WM_GETTEXT`). Se ela estiver esperando quem perguntou, as duas travam.
pub fn foreground_handle() -> isize {
    // SAFETY: sem argumentos; devolve o `HWND` da janela em foco ou nulo.
    unsafe { GetForegroundWindow() as isize }
}

/// A primeira janela de primeiro nível com esta classe (o `FindWindowW("POEWindowClass")` da 0.6.0).
pub fn find_by_class(class: &str) -> Option<WindowInfo> {
    let class = crate::wide(class);
    // SAFETY: `class` termina em zero e vive durante a chamada; o título nulo quer dizer "qualquer título".
    let window = unsafe { FindWindowW(class.as_ptr(), ptr::null()) };
    info_of(window)
}

/// Junta na lista de quem chamou cada janela visível e não minimizada.
unsafe extern "system" fn collect(window: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: o `lparam` é o ponteiro para o `Vec` que `visible_windows` passou ao `EnumWindows`, vivo e sem outro
    // empréstimo enquanto a enumeração (síncrona) roda.
    let list = unsafe { &mut *(lparam as *mut Vec<HWND>) };
    list.push(window);
    1
}

/// As janelas de primeiro nível visíveis, de cima para baixo. Serve ao "existe janela do jogo aberta?" quando a classe não
/// basta (o jogo reconhecido pelo título, como no GeForce NOW).
pub fn visible_windows() -> Vec<WindowInfo> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: o callback só empurra no `Vec`, que vive até o fim da enumeração; o `EnumWindows` é síncrono.
    unsafe { EnumWindows(Some(collect), &mut handles as *mut Vec<HWND> as LPARAM) };
    handles
        .into_iter()
        .filter(|&window| {
            // SAFETY: só pergunta se a janela está visível; uma janela que fechou responde que não.
            let visible = unsafe { IsWindowVisible(window) } != 0;
            // SAFETY: só pergunta se a janela está minimizada.
            let minimized = unsafe { IsIconic(window) } != 0;
            visible && !minimized
        })
        .filter_map(info_of)
        .collect()
}

/// O retângulo de uma janela, com a borda. `None` quando ela não existe mais.
pub fn bounds(handle: isize) -> Option<Bounds> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: `rect` é local; a função só escreve nele.
    let ok = unsafe { GetWindowRect(hwnd(handle), &mut rect) } != 0;
    ok.then(|| Bounds::from_rect(&rect))
}

/// O par de bits que faz o clique atravessar a janela, o mesmo que a biblioteca de janelas (`winit`) usa.
const CLICK_THROUGH: u32 = WS_EX_TRANSPARENT | WS_EX_LAYERED;

/// Liga ou desliga bits do estilo estendido. `false` quando a janela não existe mais.
fn set_ex_style(handle: isize, bits: u32, on: bool) -> bool {
    let window = hwnd(handle);
    // SAFETY: lê o estilo estendido de uma janela deste processo; uma janela inválida devolve 0.
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    if style == 0 {
        return false;
    }
    let wanted = if on { style | bits } else { style & !bits };
    if wanted != style {
        // SAFETY: troca só bits do estilo estendido da janela; o valor antigo volta e não é usado.
        unsafe { SetWindowLongW(window, GWL_EXSTYLE, wanted as i32) };
    }
    true
}

/// Mostra um overlay **sem tirar o foco do jogo**, o ajuste que o iced não oferece (`overlays/windowed.rs`): a janela
/// perde o direito de ser ativada (`WS_EX_NOACTIVATE`, o `focusable: false` da 0.6.0), o clique atravessa até a primeira
/// medida, e ela aparece sem ser ativada (`SW_SHOWNOACTIVATE`). Quem chama a abriu escondida, ou o Windows já a teria
/// ativado ao mostrar.
///
/// `veiled`: ela nasce encoberta ([`set_veiled`]), e quem chama a descobre quando houver o que mostrar.
pub fn show_overlay(handle: isize, veiled: bool) -> bool {
    if !set_ex_style(handle, WS_EX_NOACTIVATE, true) || !set_click_through(handle, true) {
        return false;
    }
    if veiled {
        set_veiled(handle, true);
    }
    // SAFETY: só muda a visibilidade de uma janela deste processo, sem ativá-la.
    unsafe { ShowWindow(hwnd(handle), SW_SHOWNOACTIVATE) };
    true
}

/// O clique atravessa a janela até o jogo (`true`) ou para nela.
///
/// Atravessar pede a janela "em camadas" (`WS_EX_LAYERED`), e uma janela em camadas só é desenhada depois de dizer ao
/// Windows como ela se mistura com o que está atrás: aqui, inteira e opaca. Sem isto, com o DirectX 12 (o padrão do Guia
/// desde 10/12/2026), o Windows punha um retângulo preto no lugar do desenho: era a prévia do anúncio da janela de
/// preço, que nunca recebe clique (visto em 21/12/2026). O Vulkan desenhava mesmo sem o aviso, e com ele continua
/// transparente. O aviso se perde quando a janela deixa de ser em camadas, por isso vai a cada vez que ela volta a ser.
pub fn set_click_through(handle: isize, through: bool) -> bool {
    if !set_ex_style(handle, CLICK_THROUGH, through) {
        return false;
    }
    if through {
        // SAFETY: só diz como uma janela em camadas deste processo se mistura (opaca, sem cor de recorte); uma janela
        // inválida faz a função falhar.
        unsafe { SetLayeredWindowAttributes(hwnd(handle), 0, u8::MAX, LWA_ALPHA) };
    }
    true
}

/// Encobre (`true`) ou descobre a janela: encoberta, ela continua aberta, medindo e desenhando, e o Windows só não a
/// põe na tela (`DWMWA_CLOAK`). `false` quando a janela não existe mais ou o Windows recusou.
///
/// É o lugar da transparência para a janela que não tem nada a mostrar (o popup à espera do tamanho, a prévia do
/// anúncio sem linha sob o mouse): com o DirectX 12 a janela do iced não tem transparência, e o vazio dela é um
/// retângulo preto por cima do jogo.
pub fn set_veiled(handle: isize, veiled: bool) -> bool {
    let value = BOOL::from(veiled);
    // SAFETY: `value` é local e vive durante a chamada, com o tamanho informado; a função só lê dele e só muda um
    // atributo de exibição de uma janela deste processo. Uma janela inválida faz a função falhar.
    let result = unsafe {
        DwmSetWindowAttribute(hwnd(handle), DWMWA_CLOAK as u32, ptr::from_ref(&value).cast(), size_of::<BOOL>() as u32)
    };
    result >= 0
}

/// Põe um overlay neste retângulo, em pixels de verdade, sem ativá-lo nem mudar a ordem das janelas. `false` quando a
/// janela não existe mais ou não ficou onde foi pedido.
///
/// A biblioteca de janelas (`winit`) só sabe mudar lugar e tamanho em medidas "lógicas", convertidas pela escala do
/// monitor onde a janela **está**, e não do monitor para onde ela vai: com 125%, o HUD saía 25% maior (medido em
/// 06/12/2026, monitores a 100% e 125%). E, quando a janela cai num monitor de outra escala, o Windows avisa e a
/// biblioteca aumenta ou diminui a janela por conta própria, para manter o tamanho lógico. A segunda chamada é para
/// isso: se a primeira levou a janela a um monitor de outra escala e a biblioteca mexeu no tamanho, na segunda a escala
/// já é a de lá. Ela nunca foi preciso no teste (a janela já nasce no monitor de destino), e fica de garantia.
pub fn place_overlay(handle: isize, wanted: Bounds) -> bool {
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
    for _ in 0..2 {
        // SAFETY: só muda lugar e tamanho de uma janela deste processo; uma janela inválida faz a função falhar.
        let ok = unsafe {
            SetWindowPos(hwnd(handle), ptr::null_mut(), wanted.x, wanted.y, wanted.width, wanted.height, flags)
        } != 0;
        if !ok {
            return false;
        }
        if bounds(handle) == Some(wanted) {
            return true;
        }
    }
    false
}

/// Onde uma janela fica quando não está maximizada nem minimizada, e se ela está maximizada.
///
/// O retângulo é o do `GetWindowPlacement`, que o Windows guarda mesmo com a janela maximizada: é ele que volta quando
/// ela deixa de estar. Vem em coordenadas da área de trabalho (que só diferem das da tela com a barra de tarefas em
/// cima ou à esquerda), por isso só serve ao [`restore_placement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub normal: Bounds,
    pub maximized: bool,
}

/// O `WINDOWPLACEMENT` da janela como o Windows o tem agora.
fn raw_placement(handle: isize) -> Option<WINDOWPLACEMENT> {
    let origin = POINT { x: 0, y: 0 };
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        flags: 0,
        showCmd: 0,
        ptMinPosition: origin,
        ptMaxPosition: origin,
        rcNormalPosition: RECT { left: 0, top: 0, right: 0, bottom: 0 },
    };
    // SAFETY: `placement` é local, com o `length` que o Windows confere; a função só escreve nele.
    let ok = unsafe { GetWindowPlacement(hwnd(handle), &mut placement) } != 0;
    ok.then_some(placement)
}

/// Onde a janela está ([`Placement`]). `None` quando ela não existe mais.
pub fn placement(handle: isize) -> Option<Placement> {
    let placement = raw_placement(handle)?;
    let normal = Bounds::from_rect(&placement.rcNormalPosition);
    let shown = placement.showCmd;
    // Minimizada a partir de maximizada, ela volta maximizada.
    let maximized = shown == SW_SHOWMAXIMIZED as u32
        || (shown == SW_SHOWMINIMIZED as u32 && placement.flags & WPF_RESTORETOMAXIMIZED != 0);
    (normal.width > 0 && normal.height > 0).then_some(Placement { normal, maximized })
}

/// Devolve uma janela **escondida** ao retângulo que o [`placement`] deu, sem mostrá-la nem maximizá-la: quem chama a
/// mostra depois pela biblioteca de janelas (`winit`), que assim continua sabendo como ela está. Se o retângulo caiu
/// fora de todas as telas (o monitor dele foi desligado, a resolução mudou), o próprio Windows o traz para a tela.
/// `false` quando a janela não existe mais ou não ficou onde foi pedido.
///
/// A segunda chamada é a mesma do [`place_overlay`]: se a janela caiu num monitor de outra escala, a biblioteca de
/// janelas mudou o tamanho dela por conta própria, e na segunda a escala já é a de lá.
pub fn restore_placement(handle: isize, normal: Bounds) -> bool {
    let Some(mut wanted) = raw_placement(handle) else { return false };
    wanted.flags = 0;
    wanted.showCmd = SW_HIDE as u32;
    wanted.rcNormalPosition =
        RECT { left: normal.x, top: normal.y, right: normal.x + normal.width, bottom: normal.y + normal.height };
    for _ in 0..2 {
        // SAFETY: `wanted` é local e completo, com o `length` certo; a função só lê dele e só muda lugar, tamanho e
        // visibilidade de uma janela deste processo. Uma janela inválida faz a função falhar.
        let ok = unsafe { SetWindowPlacement(hwnd(handle), &wanted) } != 0;
        if !ok {
            return false;
        }
        if placement(handle).map(|now| now.normal) == Some(normal) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O teste roda numa sessão com área de trabalho ou sem ela (serviço da CI): o que se cobra é a coerência.
    #[test]
    fn a_janela_em_foco_tem_classe_e_processo_coerentes() {
        if let Some(janela) = foreground() {
            assert_ne!(janela.handle, 0);
            assert!(bounds(janela.handle).is_some(), "a janela em foco tem um retângulo");
        }
        let so_o_handle = foreground_handle();
        if so_o_handle != 0 {
            assert!(bounds(so_o_handle).is_some(), "o mesmo tipo de handle que o foreground devolve");
        }
        for janela in visible_windows().iter().take(5) {
            assert_ne!(janela.handle, 0);
        }
    }

    #[test]
    fn classe_que_nao_existe_nao_acha_janela() {
        assert_eq!(find_by_class("GuiaDoExiladoClasseQueNaoExiste"), None);
        assert_eq!(bounds(0), None, "janela nula não tem retângulo");
        assert!(!show_overlay(0, false) && !set_click_through(0, true), "janela nula não muda");
        assert!(!set_veiled(0, true) && !set_veiled(0, false), "nem se encobre");
        assert!(!place_overlay(0, Bounds { x: 0, y: 0, width: 10, height: 10 }), "nem de lugar");
        assert_eq!(placement(0), None, "janela nula não tem lugar guardado");
        assert!(!restore_placement(0, Bounds { x: 0, y: 0, width: 10, height: 10 }), "nem volta a ele");
    }
}
