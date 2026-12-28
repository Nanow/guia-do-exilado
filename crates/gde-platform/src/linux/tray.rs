//! Ícone na bandeja (área de status), por StatusNotifierItem.
//!
//! No COSMIC é o applet de status que mostra o ícone; a mesma coisa vale no KDE e em qualquer
//! ambiente com suporte a SNI. Onde não houver (GNOME sem extensão), o ícone simplesmente não
//! aparece: `start()` devolve o motivo, o app segue funcionando e a recusa vai para o `debug.log`.
//!
//! Mesmo comportamento do app em Electron: clicar no ícone mostra/esconde a janela, e o menu tem
//! "Abrir o Guia" e "Sair".
//!
//! Enquanto há versão nova, o ícone ganha um ponto no canto ([`crate::tray_mark`]), a dica passa a dizer a versão e o
//! menu ganha, em cima, o "Atualizar para a X", que abre o Guia com o aviso. Nada é instalado por aqui.

use std::sync::mpsc::{self, Receiver, Sender};

use gde_core::{Dictionary, UiLang};
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

/// O que o jogador pediu pelo ícone da bandeja (o mesmo pedido no Windows).
pub use crate::platform::TrayRequest as Request;
use crate::platform::TrayUpdate;

/// O ícone do app em cada lado que um painel costuma pedir. Vão todos: o painel escolhe o que lhe serve, e os
/// de 16 a 32 são o desenho simplificado, feito para esse tamanho (`assets/icones/app/pequeno.svg`).
const PNGS: [&[u8]; 6] = [
    include_bytes!("../../../../assets/icones/app/16.png"),
    include_bytes!("../../../../assets/icones/app/22.png"),
    include_bytes!("../../../../assets/icones/app/24.png"),
    include_bytes!("../../../../assets/icones/app/32.png"),
    include_bytes!("../../../../assets/icones/app/48.png"),
    include_bytes!("../../../../assets/icones/app/64.png"),
];

/// Ícone do app, já em ARGB32 (o formato que o SNI pede), decodificado dos PNG embutidos. Com `dot`, cada lado leva o
/// ponto de aviso da versão nova, nessa cor.
fn icon(dot: Option<[u8; 3]>) -> Vec<ksni::Icon> {
    PNGS.iter()
        .filter_map(|png| image::load_from_memory_with_format(png, image::ImageFormat::Png).ok())
        .map(|image| {
            let mut rgba = image.to_rgba8();
            if let Some(dot) = dot {
                crate::tray_mark::paint(&mut rgba, dot);
            }
            let (width, height) = rgba.dimensions();
            // RGBA → ARGB em ordem de rede (big-endian), como manda a especificação.
            let data = rgba
                .pixels()
                .flat_map(|p| [p.0[3], p.0[0], p.0[1], p.0[2]])
                .collect();
            ksni::Icon { width: width as i32, height: height as i32, data }
        })
        .collect()
}

struct Item {
    dict: Dictionary,
    sender: Sender<Request>,
    icon: Vec<ksni::Icon>,
    /// A versão nova que o atualizador achou. Com ela, `icon` já é o desenho com o ponto de aviso.
    update: Option<TrayUpdate>,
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
            description: match &self.update {
                Some(update) => self.dict.tp("tray.tipUpdate", &[("v", &update.version)]),
                None => self.dict.t("tray.tip"),
            },
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.ask(Request::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        // Versão nova: o item de cima abre o Guia com o aviso. Quem decide instalar é o jogador, lá.
        let offer = self.update.as_ref().map(|update| {
            StandardItem {
                label: self.dict.tp("tray.update", &[("v", &update.version)]),
                activate: Box::new(|item: &mut Self| item.ask(Request::Update)),
                ..Default::default()
            }
            .into()
        });
        let fixed = [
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
        ];
        offer.into_iter().chain(fixed).collect()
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
        let item = Item { dict: Dictionary::new(lang), sender, icon: icon(None), update: None };
        let handle = item.spawn().map_err(|err| err.to_string())?;
        Ok((Self { handle }, requests))
    }

    /// Troca o idioma do menu (Configurações → Idioma).
    pub fn set_lang(&self, lang: UiLang) {
        self.handle.update(|item| item.dict = Dictionary::new(lang));
    }

    /// A versão nova (ou `None`): troca o desenho do ícone, a dica e o menu. Igual ao que já está, não redesenha.
    pub fn set_update(&self, update: Option<TrayUpdate>) {
        self.handle.update(|item| {
            if item.update != update {
                item.icon = icon(update.as_ref().map(|update| update.dot));
                item.update = update;
            }
        });
    }
}

impl crate::platform::TrayIcon for Tray {
    /// Chamada pelo caminho explícito: dentro de um `impl` de trait, `self.set_lang(…)` também
    /// acharia o método de cima, mas deixar escrito evita a dúvida de quem lê.
    fn set_lang(&self, lang: UiLang) {
        Tray::set_lang(self, lang);
    }

    fn set_update(&self, update: Option<TrayUpdate>) {
        Tray::set_update(self, update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_icone_vira_argb32_em_cada_lado() {
        let icons = icon(None);
        let lados: Vec<i32> = icons.iter().map(|icon| icon.width).collect();
        assert_eq!(lados, [16, 22, 24, 32, 48, 64], "todos os PNG do app têm de decodificar");
        for icon in &icons {
            assert_eq!(icon.height, icon.width, "quadrado");
            assert_eq!(icon.data.len(), (icon.width * icon.width * 4) as usize, "4 bytes por pixel");
        }
    }

    /// Com versão nova, cada lado do ícone leva o ponto: mesmo tamanho, outro desenho.
    #[test]
    fn o_icone_com_aviso_tem_o_ponto_em_cada_lado() {
        let (plain, marked) = (icon(None), icon(Some([0xff, 0x9b, 0x4a])));
        assert_eq!(plain.len(), marked.len());
        for (plain, marked) in plain.iter().zip(&marked) {
            assert_eq!((plain.width, plain.height), (marked.width, marked.height));
            assert_ne!(plain.data, marked.data, "{}: o ponto não foi pintado", plain.width);
        }
    }
}
