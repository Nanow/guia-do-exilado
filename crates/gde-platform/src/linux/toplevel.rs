//! Reserva do Wayland: listar as janelas abertas pelo protocolo do compositor.
//!
//! Serve a uma pergunta só, e é a que o X11 não responde quando não há XWayland na sessão:
//! **existe uma janela do Path of Exile 2 aberta?** — o aviso "jogo não encontrado" do app em Electron
//! (`gameWindowExists()` no `win32.cjs`).
//!
//! Protocolo usado: `ext_foreign_toplevel_list_v1`, **medido como presente** neste compositor
//! (na prova de conceito). Ele dá `app_id` e título de cada janela, e de propósito **não** diz qual está em
//! foco — para isso existe o `zcosmic_toplevel_info_v1`, cujo crate pronto é GPL-3 e não pode
//! entrar num app MIT. Quem responde foco aqui é o XWayland (`linux::focus`), que é onde o jogo
//! roda sob Proton.
//!
//! Tudo o que entra aqui é `wayland-client` + `wayland-protocols`, os dois MIT.

use std::collections::HashMap;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self as handle, ExtForeignToplevelHandleV1,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::{
    self as list, ExtForeignToplevelListV1,
};

use crate::game_window::GameMatcher;

/// Uma janela que o compositor conhece.
#[derive(Debug, Clone, Default)]
pub struct Window {
    pub app_id: String,
    pub title: String,
}

/// O que as respostas do compositor vão enchendo.
#[derive(Default)]
struct Windows {
    /// Por objeto do protocolo, porque é assim que os avisos chegam.
    por_janela: HashMap<u32, Window>,
}

/// Lista de janelas do compositor, mantida aberta enquanto o app vive.
pub struct Toplevels {
    conn: Connection,
    queue: EventQueue<Windows>,
    estado: Windows,
    _lista: ExtForeignToplevelListV1,
}

impl Toplevels {
    /// Liga-se ao compositor. `None` quando não há Wayland na sessão ou o compositor não expõe o
    /// protocolo (aí o app fica só com o X11).
    pub fn connect() -> Option<Self> {
        let conn = Connection::connect_to_env().ok()?;
        let (globais, queue) = registry_queue_init::<Windows>(&conn).ok()?;
        let lista: ExtForeignToplevelListV1 = globais.bind(&queue.handle(), 1..=1, ()).ok()?;
        let mut eu = Self { conn, queue, estado: Windows::default(), _lista: lista };
        // O compositor manda as janelas que já existem na primeira volta.
        eu.refresh();
        Some(eu)
    }

    /// Lê o que o compositor mandou desde a última vez.
    fn refresh(&mut self) {
        let _ = self.conn.flush();
        let _ = self.queue.roundtrip(&mut self.estado);
    }

    /// As janelas abertas agora.
    pub fn windows(&mut self) -> Vec<Window> {
        self.refresh();
        self.estado.por_janela.values().cloned().collect()
    }

    /// Existe janela do jogo aberta? A pergunta é respondida pela mesma cascata de regras do
    /// X11 — `app_id` no lugar da classe.
    pub fn game_window_exists(&mut self, matcher: &GameMatcher) -> bool {
        self.windows().iter().any(|j| matcher.match_game(&j.app_id, &j.title).matched())
    }
}

// O registro precisa de um `Dispatch` mesmo que o app não ouça mudança de global nenhuma.
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Windows {
    fn event(
        _estado: &mut Self,
        _registro: &wl_registry::WlRegistry,
        _evento: wl_registry::Event,
        _dados: &GlobalListContents,
        _conn: &Connection,
        _fila: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for Windows {
    fn event(
        estado: &mut Self,
        _lista: &ExtForeignToplevelListV1,
        evento: list::Event,
        _dados: &(),
        _conn: &Connection,
        _fila: &QueueHandle<Self>,
    ) {
        if let list::Event::Toplevel { toplevel } = evento {
            estado.por_janela.insert(id_de(&toplevel), Window::default());
        }
    }

    // O evento `toplevel` cria um objeto novo do protocolo; o wayland-client exige que o app
    // diga qual interface nasce ali — sem isto ele entra em pânico no primeiro evento.
    wayland_client::event_created_child!(Windows, ExtForeignToplevelListV1, [
        list::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for Windows {
    fn event(
        estado: &mut Self,
        janela: &ExtForeignToplevelHandleV1,
        evento: handle::Event,
        _dados: &(),
        _conn: &Connection,
        _fila: &QueueHandle<Self>,
    ) {
        let chave = id_de(janela);
        match evento {
            handle::Event::AppId { app_id } => {
                estado.por_janela.entry(chave).or_default().app_id = app_id;
            }
            handle::Event::Title { title } => {
                estado.por_janela.entry(chave).or_default().title = title;
            }
            handle::Event::Closed => {
                estado.por_janela.remove(&chave);
                janela.destroy();
            }
            // `identifier` e `done` não interessam: o app só quer app_id e título.
            _ => {}
        }
    }
}

fn id_de(janela: &ExtForeignToplevelHandleV1) -> u32 {
    janela.id().protocol_id()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roda de verdade quando há compositor com o protocolo (é o caso desta máquina) e não faz
    /// nada quando não há — `cargo test` precisa passar também sem sessão gráfica.
    #[test]
    fn lista_as_janelas_do_compositor_quando_ele_deixa() {
        let Some(mut toplevels) = Toplevels::connect() else {
            return;
        };
        let janelas = toplevels.windows();
        // Numa sessão gráfica aberta sempre há alguma janela; o que importa é não travar nem
        // explodir, e a resposta ser coerente com o casamento do jogo.
        let matcher = GameMatcher::new(crate::game_window::Host::Linux);
        let tem_jogo = toplevels.game_window_exists(&matcher);
        assert_eq!(
            tem_jogo,
            janelas.iter().any(|j| matcher.match_game(&j.app_id, &j.title).matched()),
            "a mesma lista tem de dar a mesma resposta"
        );
    }
}
