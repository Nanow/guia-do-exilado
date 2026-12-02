//! O compositor sabe desenhar overlays?
//!
//! Os overlays usam o `wlr-layer-shell`: sway, Hyprland, KDE e COSMIC têm; o GNOME, não. A pergunta é
//! feita **antes** de subir a thread dos overlays, porque lá dentro a falta do protocolo é um pânico do
//! pacote, e não um erro que dê para tratar.

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

/// A versão mais antiga do protocolo que o `iced_layershell` aceita.
const MIN_VERSION: u32 = 3;

struct Nobody;

impl Dispatch<WlRegistry, GlobalListContents> for Nobody {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// Há Wayland nesta sessão e o compositor oferece o `zwlr_layer_shell_v1`?
pub fn available() -> bool {
    let Ok(conn) = Connection::connect_to_env() else { return false };
    let Ok((globals, _queue)) = registry_queue_init::<Nobody>(&conn) else { return false };
    let wanted = ZwlrLayerShellV1::interface().name;
    globals
        .contents()
        .with_list(|list| list.iter().any(|g| g.interface == wanted && g.version >= MIN_VERSION))
}
