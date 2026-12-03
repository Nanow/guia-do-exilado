//! Ícone na bandeja (área de status), por StatusNotifierItem.
//!
//! No COSMIC é o applet de status que mostra o ícone; a mesma coisa vale no KDE e em qualquer
//! ambiente com suporte a SNI. Onde não houver (GNOME sem extensão), o ícone simplesmente não
//! aparece: `start()` devolve o motivo, o app segue funcionando e a recusa vai para o `debug.log`.
//!
//! Mesmo comportamento do app atual: clicar no ícone mostra/esconde a janela, e o menu tem
//! "Abrir o Guia" e "Sair".

use std::sync::mpsc::{self, Receiver, Sender};

use gde_core::{Dictionary, UiLang};
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

/// O que o jogador pediu pelo ícone da bandeja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Clique no ícone: mostra se está escondida, esconde se está à vista.
    Toggle,
    /// "Abrir o Guia".
    Show,
    /// "Sair" — fecha o app de verdade (fechar no X só esconde).
    Quit,
}

/// Ícone do app, já em ARGB32 (o formato que o SNI pede), decodificado do PNG embutido.
fn icon() -> Vec<ksni::Icon> {
    const PNG: &[u8] = include_bytes!("../../../../assets/icones/app.png");
    let Ok(image) = image::load_from_memory_with_format(PNG, image::ImageFormat::Png) else {
        return Vec::new();
    };
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    // RGBA → ARGB em ordem de rede (big-endian), como manda a especificação.
    let data = rgba
        .pixels()
        .flat_map(|p| [p.0[3], p.0[0], p.0[1], p.0[2]])
        .collect();
    vec![ksni::Icon { width: width as i32, height: height as i32, data }]
}

struct Item {
    dict: Dictionary,
    sender: Sender<Request>,
    icon: Vec<ksni::Icon>,
}

impl Item {
    fn ask(&self, request: Request) {
        let _ = self.sender.send(request);
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        crate::paths::APP_DIR.to_owned()
    }

    fn title(&self) -> String {
        self.dict.t("app.name")
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: String::new(),
            icon_pixmap: self.icon.clone(),
            title: self.dict.t("app.name"),
            description: self.dict.t("tray.tip"),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.ask(Request::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: self.dict.t("tray.open"),
                activate: Box::new(|item: &mut Self| item.ask(Request::Show)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: self.dict.t("tray.quit"),
                activate: Box::new(|item: &mut Self| item.ask(Request::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Ícone vivo na bandeja. Soltar isto tira o ícone.
pub struct Tray {
    handle: ksni::blocking::Handle<Item>,
}

impl Tray {
    /// Põe o ícone na bandeja. Devolve o erro quando o ambiente não tem suporte a SNI.
    pub fn start(lang: UiLang) -> Result<(Self, Receiver<Request>), String> {
        let (sender, requests) = mpsc::channel();
        let item = Item { dict: Dictionary::new(lang), sender, icon: icon() };
        let handle = item.spawn().map_err(|err| err.to_string())?;
        Ok((Self { handle }, requests))
    }

    /// Troca o idioma do menu (Configurações → Idioma).
    pub fn set_lang(&self, lang: UiLang) {
        self.handle.update(|item| item.dict = Dictionary::new(lang));
    }
}

impl crate::platform::TrayIcon for Tray {
    /// Chamada pelo caminho explícito: dentro de um `impl` de trait, `self.set_lang(…)` também
    /// acharia o método de cima, mas deixar escrito evita a dúvida de quem lê.
    fn set_lang(&self, lang: UiLang) {
        Tray::set_lang(self, lang);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_icone_vira_argb32_de_64_por_64() {
        let icons = icon();
        assert_eq!(icons.len(), 1, "o PNG do app tem de decodificar");
        let icon = &icons[0];
        assert_eq!((icon.width, icon.height), (64, 64));
        assert_eq!(icon.data.len(), 64 * 64 * 4, "4 bytes por pixel");
    }
}
