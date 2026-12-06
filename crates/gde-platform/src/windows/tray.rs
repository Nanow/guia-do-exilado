//! Ícone na área de notificação do Windows, pelo crate `tray-icon` (MIT ou Apache-2.0, o da Tauri).
//!
//! O mesmo comportamento do Linux e do app em Electron: clicar no ícone mostra ou esconde a janela, e o menu (botão
//! direito) tem "Abrir o Guia" e "Sair". O ícone vive numa thread só dele, com o laço de mensagens do Windows que o
//! `tray-icon` pede; a troca de idioma chega a ela por um canal, com o [`Waker`] para acordá-la.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, Once};

use gde_core::{Dictionary, UiLang};
use gde_win32::messages::{self, Event, Waker};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub use crate::platform::TrayRequest as Request;

/// O ícone gravado no `.exe` (`empacotamento/windows/guia-do-exilado.rc`): o Windows escolhe nele o lado certo.
const EXE_ICON: u16 = 1;

/// Sem o ícone do `.exe` (os testes, que são outro programa), o PNG do app.
const PNG: &[u8] = include_bytes!("../../../../assets/icones/app/32.png");

const OPEN: &str = "abrir";
const QUIT: &str = "sair";

/// Para onde os cliques vão. Os tratadores do `tray-icon` são do processo e só podem ser postos uma vez; o canal fica
/// aqui para uma bandeja nova poder trocá-lo.
static REQUESTS: Mutex<Option<Sender<Request>>> = Mutex::new(None);
static HANDLERS: Once = Once::new();

fn forward(request: Request) {
    if let Ok(saida) = REQUESTS.lock() {
        if let Some(saida) = saida.as_ref() {
            let _ = saida.send(request);
        }
    }
}

fn install_handlers() {
    HANDLERS.call_once(|| {
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                forward(Request::Toggle);
            }
        }));
        MenuEvent::set_event_handler(Some(|event: MenuEvent| match event.id().0.as_str() {
            OPEN => forward(Request::Show),
            QUIT => forward(Request::Quit),
            _ => {}
        }));
    });
}

fn png_icon() -> Option<Icon> {
    let rgba = image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

fn app_icon() -> Option<Icon> {
    let lado = gde_win32::system::small_icon_size();
    Icon::from_resource(EXE_ICON, Some((lado, lado))).ok().or_else(png_icon)
}

/// O ícone no ar e os itens do menu, para trocar o idioma. Vive só na thread da bandeja.
struct Live {
    icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
}

impl Live {
    fn build(lang: UiLang) -> Result<Self, String> {
        let dict = Dictionary::new(lang);
        let open = MenuItem::with_id(OPEN, dict.t("tray.open"), true, None);
        let quit = MenuItem::with_id(QUIT, dict.t("tray.quit"), true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit]).map_err(|err| err.to_string())?;
        let mut builder =
            TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip(dict.t("tray.tip"));
        if let Some(icon) = app_icon() {
            builder = builder.with_icon(icon);
        }
        let icon = builder.build().map_err(|err| err.to_string())?;
        Ok(Self { icon, open, quit })
    }

    fn set_lang(&self, lang: UiLang) {
        let dict = Dictionary::new(lang);
        self.open.set_text(dict.t("tray.open"));
        self.quit.set_text(dict.t("tray.quit"));
        let _ = self.icon.set_tooltip(Some(dict.t("tray.tip")));
    }
}

/// Ícone vivo na bandeja. Soltar isto tira o ícone.
pub struct Tray {
    langs: Sender<UiLang>,
    waker: Waker,
}

impl Tray {
    /// Põe o ícone na bandeja. Devolve o erro quando o Windows recusou (sem a barra de tarefas, por exemplo).
    pub fn start(lang: UiLang) -> Result<(Self, Receiver<Request>), String> {
        let (sender, requests) = mpsc::channel();
        if let Ok(mut saida) = REQUESTS.lock() {
            *saida = Some(sender);
        }
        install_handlers();
        let (langs, inbox) = mpsc::channel::<UiLang>();
        let (ready, answer) = mpsc::channel::<Result<Waker, String>>();
        std::thread::Builder::new()
            .name("gde-bandeja".into())
            .spawn(move || {
                gde_win32::system::make_thread_dpi_aware();
                let waker = messages::prepare();
                let live = match Live::build(lang) {
                    Ok(live) => live,
                    Err(err) => {
                        let _ = ready.send(Err(err));
                        return;
                    }
                };
                let _ = ready.send(Ok(waker));
                messages::run(|event| {
                    if event == Event::Wake {
                        while let Ok(lang) = inbox.try_recv() {
                            live.set_lang(lang);
                        }
                    }
                });
                // Soltar o `TrayIcon` tira o ícone da bandeja, na mesma thread que o criou.
                drop(live);
            })
            .map_err(|err| err.to_string())?;
        let waker = answer.recv().map_err(|_| "a thread da bandeja não subiu".to_owned())??;
        Ok((Self { langs, waker }, requests))
    }
}

impl crate::platform::TrayIcon for Tray {
    fn set_lang(&self, lang: UiLang) {
        if self.langs.send(lang).is_ok() {
            self.waker.wake();
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.waker.quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O teste não põe ícone nenhum na bandeja do jogador: confere só a reserva do ícone.
    #[test]
    fn o_png_do_app_vira_icone() {
        assert!(png_icon().is_some());
    }
}
