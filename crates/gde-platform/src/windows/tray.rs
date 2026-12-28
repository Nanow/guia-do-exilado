//! Ícone na área de notificação do Windows, pelo crate `tray-icon` (MIT ou Apache-2.0, o da Tauri).
//!
//! O mesmo comportamento do Linux e do app em Electron: clicar no ícone mostra ou esconde a janela, e o menu (botão
//! direito) tem "Abrir o Guia" e "Sair". O ícone vive numa thread só dele, com o laço de mensagens do Windows que o
//! `tray-icon` pede; a troca de idioma e a versão nova chegam a ela por um canal, com o [`Waker`] para acordá-la.
//!
//! Enquanto há versão nova, o ícone ganha um ponto no canto ([`crate::tray_mark`]), a dica passa a dizer a versão e o
//! menu ganha, em cima, o "Atualizar para a X", que abre o Guia com o aviso. Nada é instalado por aqui.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, Once};

use gde_core::{Dictionary, UiLang};
use gde_win32::messages::{self, Event, Waker};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::TrayUpdate;
pub use crate::platform::TrayRequest as Request;

/// O ícone gravado no `.exe` (`empacotamento/windows/guia-do-exilado.rc`): o Windows escolhe nele o lado certo.
const EXE_ICON: u16 = 1;

/// Os PNG do app, do menor para o maior: sem o ícone do `.exe` (os testes, que são outro programa) e para o ícone com o
/// ponto de aviso, que é pintado por cima do desenho. Os de 16 a 32 são o desenho simplificado, feito para a bandeja.
const PNGS: [(u32, &[u8]); 4] = [
    (16, include_bytes!("../../../../assets/icones/app/16.png")),
    (24, include_bytes!("../../../../assets/icones/app/24.png")),
    (32, include_bytes!("../../../../assets/icones/app/32.png")),
    (48, include_bytes!("../../../../assets/icones/app/48.png")),
];

const OPEN: &str = "abrir";
const QUIT: &str = "sair";
const UPDATE: &str = "atualizar";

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
            UPDATE => forward(Request::Update),
            _ => {}
        }));
    });
}

/// O PNG do app para um ícone deste lado: o menor que o cobre, ou o maior que há. Com `dot`, leva o ponto de aviso.
fn png_icon(side: u32, dot: Option<[u8; 3]>) -> Option<Icon> {
    let (_, png) = PNGS.iter().find(|(size, _)| *size >= side).or(PNGS.last())?;
    let mut rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
    if let Some(dot) = dot {
        crate::tray_mark::paint(&mut rgba, dot);
    }
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

/// O ícone da bandeja. Sem aviso é o do `.exe`; com aviso, o PNG com o ponto pintado.
fn app_icon(dot: Option<[u8; 3]>) -> Option<Icon> {
    let lado = gde_win32::system::small_icon_size();
    match dot {
        Some(_) => png_icon(lado, dot),
        None => Icon::from_resource(EXE_ICON, Some((lado, lado))).ok().or_else(|| png_icon(lado, None)),
    }
}

/// O que chega à thread da bandeja.
enum Change {
    Lang(UiLang),
    Update(Option<TrayUpdate>),
}

/// O ícone no ar e os itens do menu, para trocar o idioma e o aviso. Vive só na thread da bandeja.
struct Live {
    icon: TrayIcon,
    menu: Menu,
    open: MenuItem,
    quit: MenuItem,
    /// O "Atualizar para a X", enquanto há versão nova.
    offer: Option<MenuItem>,
    lang: UiLang,
    update: Option<TrayUpdate>,
}

impl Live {
    fn build(lang: UiLang) -> Result<Self, String> {
        let dict = Dictionary::new(lang);
        let open = MenuItem::with_id(OPEN, dict.t("tray.open"), true, None);
        let quit = MenuItem::with_id(QUIT, dict.t("tray.quit"), true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit]).map_err(|err| err.to_string())?;
        // O menu é uma alça: a cópia que fica aqui mexe no mesmo menu que o ícone mostra.
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(false)
            .with_tooltip(dict.t("tray.tip"));
        if let Some(icon) = app_icon(None) {
            builder = builder.with_icon(icon);
        }
        let icon = builder.build().map_err(|err| err.to_string())?;
        Ok(Self { icon, menu, open, quit, offer: None, lang, update: None })
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Lang(lang) => {
                self.lang = lang;
                self.write();
            }
            Change::Update(update) if update != self.update => {
                self.update = update;
                self.write();
                let _ = self.icon.set_icon(app_icon(self.update.as_ref().map(|update| update.dot)));
            }
            Change::Update(_) => {}
        }
    }

    /// Escreve os textos no idioma de agora: os dois itens de sempre, o do aviso e a dica.
    fn write(&mut self) {
        let dict = Dictionary::new(self.lang);
        self.open.set_text(dict.t("tray.open"));
        self.quit.set_text(dict.t("tray.quit"));
        match &self.update {
            Some(update) => {
                let version = [("v", update.version.as_str())];
                let label = dict.tp("tray.update", &version);
                match &self.offer {
                    Some(item) => item.set_text(label),
                    None => {
                        let item = MenuItem::with_id(UPDATE, label, true, None);
                        if self.menu.prepend(&item).is_ok() {
                            self.offer = Some(item);
                        }
                    }
                }
                let _ = self.icon.set_tooltip(Some(dict.tp("tray.tipUpdate", &version)));
            }
            None => {
                if let Some(item) = self.offer.take() {
                    let _ = self.menu.remove(&item);
                }
                let _ = self.icon.set_tooltip(Some(dict.t("tray.tip")));
            }
        }
    }
}

/// Ícone vivo na bandeja. Soltar isto tira o ícone.
pub struct Tray {
    changes: Sender<Change>,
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
        let (changes, inbox) = mpsc::channel::<Change>();
        let (ready, answer) = mpsc::channel::<Result<Waker, String>>();
        std::thread::Builder::new()
            .name("gde-bandeja".into())
            .spawn(move || {
                gde_win32::system::make_thread_dpi_aware();
                let waker = messages::prepare();
                let mut live = match Live::build(lang) {
                    Ok(live) => live,
                    Err(err) => {
                        let _ = ready.send(Err(err));
                        return;
                    }
                };
                let _ = ready.send(Ok(waker));
                messages::run(|event| {
                    if event == Event::Wake {
                        while let Ok(change) = inbox.try_recv() {
                            live.apply(change);
                        }
                    }
                });
                // Soltar o `TrayIcon` tira o ícone da bandeja, na mesma thread que o criou.
                drop(live);
            })
            .map_err(|err| err.to_string())?;
        let waker = answer.recv().map_err(|_| "a thread da bandeja não subiu".to_owned())??;
        Ok((Self { changes, waker }, requests))
    }

    fn send(&self, change: Change) {
        if self.changes.send(change).is_ok() {
            self.waker.wake();
        }
    }
}

impl crate::platform::TrayIcon for Tray {
    fn set_lang(&self, lang: UiLang) {
        self.send(Change::Lang(lang));
    }

    fn set_update(&self, update: Option<TrayUpdate>) {
        self.send(Change::Update(update));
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

    /// O teste não põe ícone nenhum na bandeja do jogador: confere só a reserva do ícone, com e sem o ponto de aviso,
    /// em cada tamanho que a bandeja pede (100% a 300% de escala).
    #[test]
    fn o_png_do_app_vira_icone() {
        for side in [16, 20, 24, 32, 40, 48, 64] {
            assert!(png_icon(side, None).is_some(), "{side}");
            assert!(png_icon(side, Some([0xff, 0x9b, 0x4a])).is_some(), "{side} com o ponto");
        }
    }
}
