//! Onde está o `Client.txt` do Path of Exile 2 — versão Linux.
//!
//! Porte de `electron/poe-paths.cjs`, que olha só o disco: os mesmos três nomes de arquivo, a
//! mesma ideia de "procure nas bibliotecas da Steam e nas pastas padrão", o mesmo resultado
//! ordenado pelo mais recém-modificado e a mesma lista de pastas guardada por 10 minutos.
//!
//! O que muda do Windows, e por quê: lá a busca varre as letras de unidade; aqui não existem
//! letras. As pastas são as da Steam no Linux (`~/.local/share/Steam` e companhia, mais o que o
//! `libraryfolders.vdf` listar) e, como reserva, os prefixos Wine/Proton — onde um cliente da GGG
//! instalado à mão deixaria o log. O AppID 2694490 foi confirmado com o jogo rodando.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// Nomes que o jogo usa, na ordem em que o app em Electron procura.
pub const LOG_NAMES: [&str; 3] = ["LatestClient.txt", "Client.txt", "KakaoClient.txt"];

/// AppID do PoE 2 na Steam — medido com o jogo aberto (classe X11 `steam_app_2694490`).
pub const STEAM_APP_ID: &str = "2694490";

/// Nome da pasta do jogo dentro de `steamapps/common`.
const GAME_DIR: &str = "Path of Exile 2";

/// Igual ao app em Electron: montar a lista custa várias chamadas ao disco e o modo automático
/// pergunta de 15 em 15 segundos.
const FOLDERS_TTL: Duration = Duration::from_secs(10 * 60);

/// Um candidato encontrado no disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientLog {
    pub file: PathBuf,
    /// Modificado em (para ordenar do mais recente para o mais antigo).
    pub modified: SystemTime,
    pub size: u64,
}

/// Caminhos `"path"  "..."` do `libraryfolders.vdf`.
///
/// Feito à mão, sem biblioteca de VDF: é uma linha de regex no app em Electron e o formato é estável
/// desde 2021. No Linux não há `\\` para desdobrar, mas o desdobramento fica — um `.vdf` copiado
/// de uma instalação Windows é um arquivo possível.
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let mut saida = Vec::new();
    for linha in text.lines() {
        let Some(resto) = linha.trim().strip_prefix("\"path\"") else { continue };
        let mut partes = resto.split('"');
        partes.next(); // o espaço entre a chave e o valor
        if let Some(caminho) = partes.next() {
            if !caminho.is_empty() {
                saida.push(PathBuf::from(caminho.replace("\\\\", "\\")));
            }
        }
    }
    saida
}

/// Pastas onde a Steam pode estar instalada nesta máquina.
///
/// A primeira é a padrão desta instalação (medida); as outras cobrem o link `~/.steam`, a Steam
/// em Flatpak e a instalação antiga em `~/.steam/steam`.
fn steam_roots(home: &Path) -> Vec<PathBuf> {
    let candidatas = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ];
    let mut saida: Vec<PathBuf> = Vec::new();
    for raiz in candidatas {
        // `~/.steam/root` é link para a mesma pasta: canoniza para não listar duas vezes.
        let real = fs::canonicalize(&raiz).unwrap_or(raiz);
        if real.join("steamapps").is_dir() && !saida.contains(&real) {
            saida.push(real);
        }
    }
    saida
}

/// Bibliotecas da Steam: as raízes mais o que o `libraryfolders.vdf` listar (HD externo, segundo
/// disco). É onde o jogo pode estar instalado.
pub fn steam_libraries(home: &Path) -> Vec<PathBuf> {
    let mut saida = steam_roots(home);
    for raiz in saida.clone() {
        let vdf = raiz.join("steamapps/libraryfolders.vdf");
        let Ok(texto) = fs::read_to_string(&vdf) else { continue };
        for caminho in parse_library_folders(&texto) {
            if caminho.join("steamapps").is_dir() && !saida.contains(&caminho) {
                saida.push(caminho);
            }
        }
    }
    saida
}

/// Pastas do jogo, da mais provável para a menos provável.
///
/// Primeiro a instalação da Steam (é o caso medido aqui); depois o prefixo Proton do AppID
/// 2694490, onde cairia um cliente da GGG instalado dentro do prefixo; por último os prefixos
/// Wine comuns (`~/.wine`, o padrão do Lutris e o que `WINEPREFIX` apontar).
pub fn game_folders(home: &Path) -> Vec<PathBuf> {
    let mut saida: Vec<PathBuf> = Vec::new();
    let mut juntar = |pasta: PathBuf| {
        if !saida.contains(&pasta) {
            saida.push(pasta);
        }
    };

    let bibliotecas = steam_libraries(home);
    for lib in &bibliotecas {
        juntar(lib.join("steamapps/common").join(GAME_DIR));
    }
    for lib in &bibliotecas {
        let pfx = lib.join("steamapps/compatdata").join(STEAM_APP_ID).join("pfx");
        for pasta in prefix_folders(&pfx) {
            juntar(pasta);
        }
    }

    let mut prefixos = vec![home.join(".wine"), home.join("Games/path-of-exile-2")];
    if let Some(dir) = std::env::var_os("WINEPREFIX") {
        if !dir.is_empty() {
            prefixos.insert(0, PathBuf::from(dir));
        }
    }
    for prefixo in prefixos {
        for pasta in prefix_folders(&prefixo) {
            juntar(pasta);
        }
    }
    saida
}

/// Dentro de um prefixo Wine/Proton, onde um cliente da GGG guardaria o log.
fn prefix_folders(prefixo: &Path) -> Vec<PathBuf> {
    let drive_c = prefixo.join("drive_c");
    vec![
        drive_c.join("Program Files (x86)/Grinding Gear Games").join(GAME_DIR),
        drive_c.join("Program Files/Grinding Gear Games").join(GAME_DIR),
        drive_c.join("users/steamuser/Documents/My Games").join(GAME_DIR),
    ]
}

/// O que o cache guarda: quando foi montado, para qual `home`, e a lista.
type FoldersCache = Mutex<Option<(Instant, PathBuf, Vec<PathBuf>)>>;

/// A lista de pastas, guardada por 10 minutos (como o `foldersCache` do app em Electron).
fn cached_game_folders(home: &Path) -> Vec<PathBuf> {
    static CACHE: OnceLock<FoldersCache> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    // Com o cadeado envenenado (algum teste caiu), segue sem cache em vez de derrubar o app.
    let Ok(mut guarda) = cache.lock() else { return game_folders(home) };
    if let Some((quando, pasta, lista)) = guarda.as_ref() {
        if pasta == home && quando.elapsed() < FOLDERS_TTL {
            return lista.clone();
        }
    }
    let lista = game_folders(home);
    *guarda = Some((Instant::now(), home.to_path_buf(), lista.clone()));
    lista
}

/// Candidatos encontrados no disco, o modificado mais recentemente primeiro — igual ao
/// `findClientLogs()` de hoje.
pub fn find_client_logs() -> Vec<ClientLog> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    find_client_logs_in(&cached_game_folders(&home))
}

/// A mesma busca, em pastas escolhidas pelo chamador. É o que os testes usam (e é como o porte
/// evita depender da máquina onde o teste roda).
pub fn find_client_logs_in(folders: &[PathBuf]) -> Vec<ClientLog> {
    let mut achados = Vec::new();
    for pasta in folders {
        for nome in LOG_NAMES {
            let arquivo = pasta.join("logs").join(nome);
            let Ok(meta) = fs::metadata(&arquivo) else { continue };
            if !meta.is_file() {
                continue;
            }
            achados.push(ClientLog {
                file: arquivo,
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size: meta.len(),
            });
        }
    }
    achados.sort_by_key(|achado| std::cmp::Reverse(achado.modified));
    achados
}

/// O log que o app vai acompanhar: o escolhido pelo jogador nas Configurações (`log.file`), se
/// ainda existir; senão, o candidato mais recente.
pub fn pick_client_log(chosen: Option<&str>) -> Option<PathBuf> {
    if let Some(caminho) = chosen.map(str::trim).filter(|c| !c.is_empty()) {
        let caminho = PathBuf::from(caminho);
        if caminho.is_file() {
            return Some(caminho);
        }
    }
    find_client_logs().into_iter().next().map(|achado| achado.file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-teste-paths-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn le_os_caminhos_do_libraryfolders_vdf() {
        // Trecho do arquivo real desta máquina, com uma biblioteca em outro disco.
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/exilado/.local/share/Steam"
		"label"		""
		"apps"
		{
			"2694490"		"154619927926"
		}
	}
	"1"
	{
		"path"		"/media/nanow/DADOS/SteamLibrary"
	}
}
"#;
        assert_eq!(
            parse_library_folders(vdf),
            vec![
                PathBuf::from("/home/exilado/.local/share/Steam"),
                PathBuf::from("/media/nanow/DADOS/SteamLibrary"),
            ]
        );
    }

    #[test]
    fn vdf_de_instalacao_windows_tem_a_barra_desdobrada() {
        let vdf = "\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n";
        assert_eq!(parse_library_folders(vdf), vec![PathBuf::from("D:\\SteamLibrary")]);
    }

    #[test]
    fn vdf_sem_caminho_nao_derruba_a_leitura() {
        assert!(parse_library_folders("").is_empty());
        assert!(parse_library_folders("\"path\"\t\t\"\"").is_empty());
        assert!(parse_library_folders("{ \"label\" \"x\" }").is_empty());
    }

    #[test]
    fn acha_o_log_na_biblioteca_steam_e_no_prefixo_proton() {
        let home = pasta_de_teste("arvore");
        let steam = home.join(".local/share/Steam");
        let jogo = steam.join("steamapps/common/Path of Exile 2/logs");
        let prefixo = steam
            .join("steamapps/compatdata/2694490/pfx/drive_c/Program Files (x86)/Grinding Gear Games/Path of Exile 2/logs");
        fs::create_dir_all(&jogo).unwrap();
        fs::create_dir_all(&prefixo).unwrap();
        fs::write(jogo.join("Client.txt"), b"a").unwrap();
        fs::write(prefixo.join("Client.txt"), b"b").unwrap();
        // A lista vem com a pasta da Steam canonizada; no Windows, isso a escreve com `\\?\`.
        let steam = fs::canonicalize(&steam).unwrap();

        let pastas = game_folders(&home);
        assert!(
            pastas.contains(&steam.join("steamapps/common/Path of Exile 2")),
            "a pasta da Steam tem de estar na lista: {pastas:?}"
        );
        assert!(
            pastas.iter().any(|p| p.ends_with("Grinding Gear Games/Path of Exile 2")),
            "o prefixo Proton é a reserva: {pastas:?}"
        );
        // A instalação da Steam vem antes da reserva.
        let pos_steam = pastas.iter().position(|p| p.ends_with("steamapps/common/Path of Exile 2"));
        let pos_prefixo = pastas.iter().position(|p| p.starts_with(steam.join("steamapps/compatdata")));
        assert!(pos_steam < pos_prefixo, "{pastas:?}");

        let achados = find_client_logs_in(&pastas);
        assert_eq!(achados.len(), 2, "os dois arquivos existem: {achados:?}");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn o_mais_recente_vem_primeiro() {
        let home = pasta_de_teste("ordem");
        let logs = home.join("jogo/logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("Client.txt"), b"velho").unwrap();
        // `LatestClient.txt` gravado depois tem de vir na frente, mesmo sendo o 1º nome da lista.
        std::thread::sleep(Duration::from_millis(20));
        fs::write(logs.join("LatestClient.txt"), b"novo").unwrap();

        let achados = find_client_logs_in(&[home.join("jogo")]);
        assert_eq!(achados.len(), 2);
        assert!(achados[0].file.ends_with("LatestClient.txt"), "{achados:?}");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn pasta_sem_log_devolve_lista_vazia_sem_erro() {
        let home = pasta_de_teste("vazia");
        assert!(find_client_logs_in(&[home.join("nao-existe")]).is_empty());
    }

    #[test]
    fn o_arquivo_escolhido_pelo_jogador_manda_se_existir() {
        let home = pasta_de_teste("escolhido");
        fs::create_dir_all(&home).unwrap();
        let meu = home.join("meu-client.txt");
        fs::write(&meu, b"x").unwrap();
        assert_eq!(pick_client_log(Some(meu.to_str().unwrap())), Some(meu.clone()));
        // Escolha que não existe mais cai na busca automática (que pode achar ou não).
        let fantasma = home.join("sumiu.txt");
        assert_ne!(pick_client_log(Some(fantasma.to_str().unwrap())), Some(fantasma));
        assert_eq!(pick_client_log(Some("   ")), pick_client_log(None));
        let _ = fs::remove_dir_all(&home);
    }
}
