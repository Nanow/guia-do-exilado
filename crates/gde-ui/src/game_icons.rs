//! Os ícones dos itens do jogo — moedas, essências, presságios, runas, núcleos d'alma, fragmentos — e as figuras das
//! bases de equipamento, embutidos no executável (decisões do autor, 02/12/2026).
//!
//! São os 579 arquivos que o app em Electron guardava em `public/icons/` (576 baixados do poe.ninja, hoje pelo comando
//! `icones` do `gde-importar`, e as 3 ligas), achados pelo mesmo `icons.json` (nome em inglês, minúsculo → arquivo), que o
//! `gde-core` já carrega em [`GameData::icons`](gde_core::data::GameData). Lá, item sem ícone local caía para a imagem
//! no site do jogo; aqui não há esse pedido de rede: sem ícone, a tela mostra só o nome (4,3 MB a mais no executável,
//! em troca de nenhum host novo na lista fechada da rede). Os 576 do poe.ninja estão em WebP sem perda desde 02/12/2026:
//! os mesmos pixels do PNG que o site entrega, e 1,1 MB a menos no executável.
//!
//! As figuras das bases (`icons/bases/`, 435 WebP, as de todas as 43 classes da bancada de Craft) vêm do PoE2DB, pelo
//! caminho que os dados do Craft guardam no `img` de cada base; o cartão do item da bancada as mostra.
//!
//! Desde 04/12/2026, o resto do que o site de trade negocia (`icons/poe2db/`, 1.346 WebP, 10,5 MB: únicos, gemas,
//! frascos, charms, jewels, waystones, tablets, relíquias, as armas fora do Craft e as moedas que o poe.ninja não
//! lista) também vem do PoE2DB, pelo comando `figuras` do `gde-importar`, que põe no `icons.json` esses nomes e os das
//! 1.506 bases do Craft. A janela de preço mostra a figura do item buscado no topo.
//!
//! Cada ícone ganha um só [`Handle`], criado na primeira vez que algum é pedido. Um `Handle::from_bytes` novo a cada
//! quadro teria uma identidade nova a cada quadro, e o iced decodificaria a imagem de novo toda vez.

use std::collections::HashMap;
use std::sync::LazyLock;

use iced::widget::image::Handle;

include!(concat!(env!("OUT_DIR"), "/game_icons.rs"));

static HANDLES: LazyLock<HashMap<&'static str, Handle>> =
    LazyLock::new(|| FILES.iter().map(|(path, bytes)| (*path, Handle::from_bytes(*bytes))).collect());

/// O ícone de um caminho do `icons.json`, se ele estiver embutido.
pub fn by_path(path: &str) -> Option<Handle> {
    HANDLES.get(path).cloned()
}

/// O ícone de um item pelo nome em inglês (o do poe.ninja e dos dados), sem diferença de maiúscula.
pub fn by_name(icons: &HashMap<String, String>, english: &str) -> Option<Handle> {
    icons.get(&english.to_lowercase()).and_then(|path| by_path(path))
}

/// O caminho do ícone de um item pelo nome em inglês, só se ele estiver embutido. É o que atravessa até o processo
/// dos overlays, que não carrega o `icons.json` e acha a imagem com [`by_path`].
pub fn path_by_name(icons: &HashMap<String, String>, english: &str) -> Option<String> {
    icons.get(&english.to_lowercase()).filter(|path| HANDLES.contains_key(path.as_str())).cloned()
}

#[cfg(test)]
mod testes {
    use std::collections::HashSet;

    use super::*;

    fn mapa() -> HashMap<String, String> {
        gde_core::data::GameData::load().expect("os dados embutidos abrem").icons
    }

    /// As figuras que as bases das 43 classes do Craft usam.
    fn bases() -> HashSet<String> {
        gde_core::craft::class_slugs()
            .into_iter()
            .flat_map(|slug| gde_core::craft::class_data(slug).expect("toda classe embutida abre").bases)
            .map(|base| base.img)
            .collect()
    }

    #[test]
    fn todo_icone_abre() {
        assert!(FILES.len() >= 579, "os 579 ícones do app em Electron: {}", FILES.len());
        for (path, bytes) in FILES {
            let size = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()
                .and_then(|reader| reader.into_dimensions().ok());
            assert!(size.is_some_and(|(w, h)| w >= 32 && h >= 32), "{path}: {size:?}");
        }
    }

    #[test]
    fn todo_nome_do_mapa_tem_o_arquivo_e_todo_arquivo_tem_nome() {
        let mapa = mapa();
        for (name, path) in &mapa {
            assert!(by_path(path).is_some(), "{name} → {path} não está em assets/");
        }
        let bases = bases();
        let usados: HashSet<&str> = mapa.values().chain(&bases).map(String::as_str).collect();
        let sobras: Vec<&str> = FILES.iter().map(|(path, _)| *path).filter(|path| !usados.contains(path)).collect();
        assert!(sobras.is_empty(), "arquivo embutido que nenhum nome usa: {sobras:?}");
    }

    #[test]
    fn toda_base_do_craft_tem_a_figura() {
        let mut faltam: Vec<String> = bases().into_iter().filter(|img| by_path(img).is_none()).collect();
        faltam.sort();
        assert!(faltam.is_empty(), "base sem a figura em assets/icons/bases: {faltam:?}");
    }

    #[test]
    fn acha_pelo_nome_em_ingles_sem_diferenca_de_maiuscula() {
        let mapa = mapa();
        assert!(by_name(&mapa, "Chaos Orb").is_some());
        assert!(by_name(&mapa, "chaos orb").is_some());
        assert!(by_name(&mapa, "Sovereign Alloy").is_some(), "as ligas são WebP");
        assert!(by_name(&mapa, "Orbe do Caos").is_none(), "a chave é o nome em inglês");
        // As do PoE2DB (comando `figuras`, 04/12/2026) e as bases do Craft, pelo mesmo mapa.
        for nome in ["Headhunter", "Herald of Ice", "Ultimate Life Flask", "Amethyst Charm", "Glass Shank", "Sacramental Robe"] {
            assert!(by_name(&mapa, nome).is_some(), "{nome}");
        }
        assert!(by_name(&mapa, "Mirror of Nowhere").is_none());
    }

    #[test]
    fn o_caminho_pelo_nome_so_quando_o_icone_esta_embutido() {
        let mut mapa = mapa();
        assert_eq!(path_by_name(&mapa, "Exalted Orb").as_deref(), Some("icons/ninja/currency-exalted.webp"));
        assert_eq!(path_by_name(&mapa, "Mirror of Nowhere"), None);
        mapa.insert("orbe sem arquivo".into(), "icons/ninja/nao-existe.webp".into());
        assert_eq!(path_by_name(&mapa, "Orbe sem arquivo"), None, "caminho que o executável não tem não atravessa");
    }

    #[test]
    fn o_mesmo_icone_e_o_mesmo_handle() {
        let a = by_path("icons/ninja/currency-chaos.webp").expect("embutido");
        let b = by_path("icons/ninja/currency-chaos.webp").expect("embutido");
        assert_eq!(a.id(), b.id(), "um handle novo por quadro faria o iced decodificar de novo");
    }
}
