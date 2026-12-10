//! Onde está o Path of Building 2 e as builds salvas nele.
//!
//! **Só lê duas coisas da instalação:** a pasta do programa (a `Launch.lua`, para saber que é o PoB2, e o começo do
//! `manifest.xml`, para a versão) e a pasta `Builds/`. **Nunca** o `Settings.xml` nem o `poe_api_response.json`, que
//! ficam ao lado: o primeiro guarda o login do jogador na GGG (as chaves de acesso), o segundo a resposta da API da
//! conta. Nenhuma função daqui abre arquivo fora dessas duas pastas, e as builds são só os `.xml` de dentro de `Builds/`.
//!
//! As pastas, medidas no Linux em 04/12/2026 com o Flatpak do Rusty PoB (0.3.5, PoB2 0.23.1):
//! - **Rusty PoB pelo Flathub** (`community.pathofbuilding.PathOfBuilding`): programa em
//!   `~/.var/app/<id>/data/RustyPathOfBuilding2/`, builds em `userdata/Path of Building (PoE2)/Builds/` dentro dele.
//! - **Rusty PoB comum**: a mesma organização em `~/.local/share/RustyPathOfBuilding2/` (a pasta está no README dele; a
//!   de builds, pela mesma organização do Flatpak, não foi vista).
//!
//! No Windows (a conferir lá; nada daqui foi aberto num Windows): o **PoB2 oficial** instala o programa em
//! `%APPDATA%\Path of Building Community (PoE2)` e grava as builds em `Documentos\Path of Building (PoE2)\Builds`; o
//! Rusty PoB, que também roda lá, usaria a mesma organização do Linux dentro de `%APPDATA%`. As listas dos dois sistemas
//! saem da mesma função ([`candidates`]), testada aqui.
//!
//! **A pasta escolhida à mão** ([`install_at`], Ferramentas → PoB2) vale no lugar da procura. A pasta das builds sai dela
//! pela regra do próprio PoB2 (`Modules/Main.lua`, `self.userPath`): instalado, `userdata/Path of Building (PoE2)/Builds`
//! no Rusty PoB e `Documentos/Path of Building (PoE2)/Builds` no oficial; portátil ou pelo código-fonte, `Builds/` na
//! própria pasta. A pasta de builds trocada nas opções do PoB2 fica no `Settings.xml`, que o Guia não lê: esse caso o Guia
//! não acompanha.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gde_core::pob::{MANIFEST_HEAD_BYTES, MAX_BUILD_BYTES};

/// O id do Rusty PoB no Flathub.
pub const FLATPAK_ID: &str = "community.pathofbuilding.PathOfBuilding";

/// A pasta de dados do Rusty PoB para o PoE 2 (a do PoE 1 é `RustyPathOfBuilding1`).
const RUSTY_DIR: &str = "RustyPathOfBuilding2";

/// A pasta do jogador dentro do programa do Rusty PoB, e dentro dos Documentos no PoB2 oficial.
const USER_DIR: &str = "Path of Building (PoE2)";

/// A pasta do PoB2 oficial do Windows, dentro de `%APPDATA%`.
const OFFICIAL_DIR: &str = "Path of Building Community (PoE2)";

/// Quantas pastas abaixo de `Builds/` se procura (o PoB2 deixa o jogador criar subpastas).
const MAX_DEPTH: usize = 4;

/// Quantas builds no máximo, das mais recentes.
const MAX_BUILDS: usize = 500;

/// Qual PoB2 é.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PobKind {
    /// O Rusty PoB pelo Flathub.
    Flatpak,
    /// O Rusty PoB instalado de outro jeito (pacote, Homebrew, compilado).
    Rusty,
    /// O PoB2 oficial (Windows).
    Official,
    /// A pasta que o jogador escolheu (Ferramentas → PoB2).
    Chosen,
}

/// As pastas de partida de cada sistema. O padrão (tudo vazio) é a máquina sem pasta pessoal: não acha nada sozinho.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub home: PathBuf,
    /// A pasta de dados do sistema: `~/.local/share` no Linux, `%APPDATA%` no Windows.
    pub data: PathBuf,
    /// Os Documentos do jogador (onde o PoB2 oficial grava as builds).
    pub documents: PathBuf,
    pub windows: bool,
}

impl Places {
    /// As desta máquina, pelo crate `dirs`. `None` sem pasta pessoal.
    pub fn here() -> Option<Self> {
        let home = dirs::home_dir()?;
        Some(Self {
            data: dirs::data_dir().unwrap_or_else(|| home.join(".local/share")),
            documents: dirs::document_dir().unwrap_or_else(|| home.join("Documents")),
            home,
            windows: cfg!(windows),
        })
    }
}

/// Um lugar onde o PoB2 pode estar: o programa e a pasta das builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub kind: PobKind,
    pub program: PathBuf,
    pub builds: PathBuf,
}

/// Um PoB2 achado no disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PobInstall {
    pub kind: PobKind,
    /// A pasta com a `Launch.lua`.
    pub program: PathBuf,
    /// A pasta das builds (pode ainda não existir: o PoB2 a cria ao salvar a primeira).
    pub builds: PathBuf,
    /// A versão do PoB2, do `manifest.xml`.
    pub version: Option<String>,
}

/// Uma build salva.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildFile {
    pub path: PathBuf,
    /// O nome do arquivo sem `.xml` (é o nome que o PoB2 mostra).
    pub name: String,
    /// A subpasta dentro de `Builds/` (`minions`), vazia na raiz.
    pub folder: String,
    pub modified: SystemTime,
}

impl BuildFile {
    /// Modificada em, em milissegundos desde 1970.
    pub fn modified_ms(&self) -> i64 {
        self.modified.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    }
}

/// Os lugares onde procurar, na ordem de preferência.
pub fn candidates(places: &Places) -> Vec<Candidate> {
    let rusty = |kind, root: PathBuf| Candidate {
        kind,
        builds: root.join("userdata").join(USER_DIR).join("Builds"),
        program: root,
    };
    if places.windows {
        vec![
            Candidate {
                kind: PobKind::Official,
                program: places.data.join(OFFICIAL_DIR),
                builds: places.documents.join(USER_DIR).join("Builds"),
            },
            rusty(PobKind::Rusty, places.data.join(RUSTY_DIR)),
        ]
    } else {
        vec![
            rusty(PobKind::Flatpak, places.home.join(".var/app").join(FLATPAK_ID).join("data").join(RUSTY_DIR)),
            rusty(PobKind::Rusty, places.data.join(RUSTY_DIR)),
        ]
    }
}

/// Os PoB2 instalados nesta máquina.
pub fn find_installs() -> Vec<PobInstall> {
    find_installs_at(&Places::here().unwrap_or_default())
}

/// Os PoB2 instalados a partir destas pastas (sem pasta pessoal, nenhum).
pub fn find_installs_at(places: &Places) -> Vec<PobInstall> {
    if places.home.as_os_str().is_empty() {
        return Vec::new();
    }
    find_installs_in(&candidates(places))
}

/// Os candidatos que têm o PoB2 de verdade (a `Launch.lua` na pasta do programa).
pub fn find_installs_in(candidates: &[Candidate]) -> Vec<PobInstall> {
    candidates
        .iter()
        .filter(|c| c.program.join("Launch.lua").is_file())
        .map(|c| PobInstall {
            kind: c.kind,
            version: read_head(&c.program.join("manifest.xml"), MANIFEST_HEAD_BYTES)
                .and_then(|head| gde_core::pob::manifest_version(&head)),
            program: c.program.clone(),
            builds: c.builds.clone(),
        })
        .collect()
}

/// Por que a pasta escolhida não serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickError {
    /// Caminho pela metade (`Documentos/PoB`): sem a raiz, não se sabe de onde partir.
    Relative,
    /// A pasta não existe (ou não abre).
    NotFound,
    /// Existe, mas não tem a `Launch.lua` do PoB2 (nem em `src/`, como no código-fonte).
    NotPob,
}

/// O PoB2 da pasta escolhida à mão. Aceita o caminho como o jogador cola: com aspas, com `~`, como `file://` (o que o
/// gerenciador de arquivos copia) e até apontando para um arquivo de dentro da pasta (a `Launch.lua`, o executável).
pub fn install_at(input: &str, places: &Places) -> Result<PobInstall, PickError> {
    let path = normalize(input, &places.home);
    if !path.is_absolute() {
        return Err(PickError::Relative);
    }
    let folder = if path.is_file() { path.parent().map(Path::to_path_buf).ok_or(PickError::NotFound)? } else { path };
    if !folder.is_dir() {
        return Err(PickError::NotFound);
    }
    let program = [folder.clone(), folder.join("src")]
        .into_iter()
        .find(|dir| dir.join("Launch.lua").is_file())
        .ok_or(PickError::NotPob)?;
    let builds = builds_of(&program, places);
    find_installs_in(&[Candidate { kind: PobKind::Chosen, program, builds }]).pop().ok_or(PickError::NotPob)
}

/// A pasta das builds de um PoB2 escolhido: a primeira que já existe, na ordem do PoB2; nenhuma, a do Rusty PoB (a que o
/// PoB2 instalado cria ao salvar a primeira build).
fn builds_of(program: &Path, places: &Places) -> PathBuf {
    let mut options = vec![program.join("userdata").join(USER_DIR).join("Builds"), program.join("Builds")];
    // O oficial instalado grava nos Documentos do mesmo usuário do `AppData` (no Windows e num Wine/Proton).
    let app_data = program.ancestors().find(|dir| dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("AppData")));
    if let Some(user) = app_data.and_then(Path::parent) {
        options.push(user.join("Documents").join(USER_DIR).join("Builds"));
    }
    if !places.documents.as_os_str().is_empty() {
        options.push(places.documents.join(USER_DIR).join("Builds"));
    }
    options.iter().find(|dir| dir.is_dir()).cloned().unwrap_or_else(|| options.swap_remove(0))
}

/// O caminho como o jogador colou, limpo: sem espaços nas pontas, sem aspas em volta, `file://` vira caminho (com os
/// `%20` decodificados), e `~` vira a pasta pessoal.
fn normalize(input: &str, home: &Path) -> PathBuf {
    let mut text = input.trim();
    for quote in ['"', '\''] {
        if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
            text = text[1..text.len() - 1].trim();
        }
    }
    let decoded;
    if let Some(rest) = text.strip_prefix("file://") {
        // `file:///home/x` (sem máquina) ou `file://localhost/home/x`.
        decoded = percent_decode(rest.strip_prefix("localhost").unwrap_or(rest));
        text = &decoded;
        // `file:///C:/Users/x`, no Windows: a barra antes da letra sobra.
        let bytes = text.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            text = &text[1..];
        }
    }
    if text == "~" {
        return home.to_path_buf();
    }
    match text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")) {
        Some(rest) => home.join(rest),
        None => PathBuf::from(text),
    }
}

/// `%20` e companhia de volta para letra. Sequência quebrada fica como está.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// O começo de um arquivo de texto (o que não for UTF-8 vira `�`).
fn read_head(path: &Path, bytes: usize) -> Option<String> {
    let mut buf = Vec::with_capacity(bytes);
    fs::File::open(path).ok()?.take(bytes as u64).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// As builds (`.xml`) dentro de `Builds/` e das subpastas, da mais recente para a mais antiga. Links simbólicos não são
/// seguidos, para a busca não sair da pasta.
pub fn list_builds(builds: &Path) -> Vec<BuildFile> {
    let mut found = Vec::new();
    let mut folders = vec![(builds.to_path_buf(), 0usize)];
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                if depth + 1 < MAX_DEPTH {
                    folders.push((path, depth + 1));
                }
                continue;
            }
            let is_xml = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xml"));
            if !kind.is_file() || !is_xml {
                continue;
            }
            let Some(name) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            let sub = path.parent().and_then(|p| p.strip_prefix(builds).ok()).unwrap_or(Path::new(""));
            found.push(BuildFile {
                folder: sub.to_string_lossy().replace('\\', "/"),
                modified: entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH),
                name,
                path,
            });
        }
    }
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
    found.truncate(MAX_BUILDS);
    found
}

/// Por que uma build não foi lida do disco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    /// Não abriu (sumiu, sem permissão) ou não é texto UTF-8.
    Unreadable,
    /// Maior que [`MAX_BUILD_BYTES`].
    TooBig,
}

/// O maior `Data/Gems.lua` que se lê (o do PoB2 0.24 tem uns 700 KB).
const MAX_GEM_TABLE_BYTES: u64 = 8 * 1024 * 1024;

/// A tabela de gemas do PoB2 instalado (`Data/Gems.lua`, na pasta do programa): o nome de cada gema pelo id do jogo, para
/// a "Minha build" dar nome às gemas do planner do Maxroll (`gde_core::follow::maxroll::GemNames`). Só lê, e só esse
/// arquivo. `None` sem o arquivo.
pub fn read_gem_table(program: &Path) -> Option<String> {
    let path = program.join("Data").join("Gems.lua");
    let size = fs::metadata(&path).ok()?.len();
    if size > MAX_GEM_TABLE_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// O texto de uma build, conferindo o tamanho antes de ler.
pub fn read_build(path: &Path) -> Result<String, ReadError> {
    let size = fs::metadata(path).map_err(|_| ReadError::Unreadable)?.len();
    if size > MAX_BUILD_BYTES {
        return Err(ReadError::TooBig);
    }
    fs::read_to_string(path).map_err(|_| ReadError::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::Duration;

    /// Uma pasta de teste que some no fim.
    struct Mesa(PathBuf);

    impl Mesa {
        fn nova(nome: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-pob-{nome}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn escrever(path: &Path, texto: &str, idade: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, texto).unwrap();
        let quando = SystemTime::now() - Duration::from_secs(idade);
        fs::File::options().write(true).open(path).unwrap().set_modified(quando).unwrap();
    }

    #[test]
    fn os_lugares_do_linux_e_do_windows() {
        let linux = Places {
            home: "/home/x".into(),
            data: "/home/x/.local/share".into(),
            documents: "/home/x/Documentos".into(),
            windows: false,
        };
        assert_eq!(
            candidates(&linux),
            vec![
                Candidate {
                    kind: PobKind::Flatpak,
                    program: "/home/x/.var/app/community.pathofbuilding.PathOfBuilding/data/RustyPathOfBuilding2".into(),
                    builds: "/home/x/.var/app/community.pathofbuilding.PathOfBuilding/data/RustyPathOfBuilding2/userdata/Path of Building (PoE2)/Builds".into(),
                },
                Candidate {
                    kind: PobKind::Rusty,
                    program: "/home/x/.local/share/RustyPathOfBuilding2".into(),
                    builds: "/home/x/.local/share/RustyPathOfBuilding2/userdata/Path of Building (PoE2)/Builds".into(),
                },
            ]
        );
        let windows = Places {
            home: "C:/Users/x".into(),
            data: "C:/Users/x/AppData/Roaming".into(),
            documents: "C:/Users/x/Documents".into(),
            windows: true,
        };
        let lista = candidates(&windows);
        assert_eq!(lista[0].kind, PobKind::Official, "no Windows, o oficial primeiro");
        assert_eq!(lista[0].program, Path::new("C:/Users/x/AppData/Roaming/Path of Building Community (PoE2)"));
        assert_eq!(lista[0].builds, Path::new("C:/Users/x/Documents/Path of Building (PoE2)/Builds"));
        assert_eq!(lista[1].program, Path::new("C:/Users/x/AppData/Roaming/RustyPathOfBuilding2"));
        assert!(lista.iter().all(|c| c.kind != PobKind::Flatpak), "Flatpak só no Linux");
    }

    #[test]
    fn so_conta_a_pasta_com_launch_lua_e_le_a_versao() {
        let mesa = Mesa::nova("acha");
        let flatpak = Candidate { kind: PobKind::Flatpak, program: mesa.0.join("a"), builds: mesa.0.join("a/b") };
        let vazio = Candidate { kind: PobKind::Rusty, program: mesa.0.join("vazio"), builds: mesa.0.join("vb") };
        fs::create_dir_all(&vazio.program).unwrap();
        escrever(&flatpak.program.join("Launch.lua"), "-- PoB2", 0);
        escrever(
            &flatpak.program.join("manifest.xml"),
            "<?xml version='1.0'?>\n<PoBVersion>\n\t<Version branch=\"master\" platform=\"linux\" number=\"0.23.1\" />\n",
            0,
        );
        let achados = find_installs_in(&[flatpak.clone(), vazio]);
        assert_eq!(achados.len(), 1, "a pasta sem Launch.lua não é o PoB2");
        assert_eq!(achados[0].version.as_deref(), Some("0.23.1"));
        assert_eq!(achados[0].builds, flatpak.builds);
        fs::remove_file(flatpak.program.join("manifest.xml")).unwrap();
        assert_eq!(find_installs_in(&[flatpak])[0].version, None, "sem manifesto, versão desconhecida");
    }

    #[test]
    fn lista_so_os_xml_de_builds_da_mais_nova_para_a_mais_velha() {
        let mesa = Mesa::nova("lista");
        let userdata = mesa.0.join("userdata/Path of Building (PoE2)");
        let builds = userdata.join("Builds");
        // Vizinhos que a lista nunca pode mostrar: ficam fora de Builds/.
        escrever(&userdata.join("Settings.xml"), "<PathOfBuilding2><Accounts lastToken=\"segredo\"/></PathOfBuilding2>", 0);
        escrever(&mesa.0.join("poe_api_response.json"), "{}", 0);
        escrever(&builds.join("antiga.xml"), "<PathOfBuilding2/>", 300);
        escrever(&builds.join("minions/infernalista.xml"), "<PathOfBuilding2/>", 10);
        escrever(&builds.join("notas.txt"), "não é build", 0);
        escrever(&builds.join("MAIUSCULA.XML"), "<PathOfBuilding2/>", 100);
        escrever(&builds.join("a/b/c/d/funda.xml"), "<PathOfBuilding2/>", 0);
        let lista = list_builds(&builds);
        let nomes: Vec<(&str, &str)> = lista.iter().map(|b| (b.name.as_str(), b.folder.as_str())).collect();
        assert_eq!(nomes, vec![("infernalista", "minions"), ("MAIUSCULA", ""), ("antiga", "")]);
        assert!(lista.iter().all(|b| b.path.starts_with(&builds)), "nada fora de Builds/");
        assert!(lista[0].modified_ms() > lista[2].modified_ms());
        assert!(list_builds(&mesa.0.join("nao-existe")).is_empty());
    }

    #[test]
    fn le_a_build_conferindo_o_tamanho() {
        let mesa = Mesa::nova("le");
        let arquivo = mesa.0.join("b.xml");
        escrever(&arquivo, "<PathOfBuilding2/>", 0);
        assert_eq!(read_build(&arquivo).as_deref(), Ok("<PathOfBuilding2/>"));
        assert_eq!(read_build(&mesa.0.join("sumiu.xml")), Err(ReadError::Unreadable));
        fs::write(&arquivo, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_build(&arquivo), Err(ReadError::Unreadable), "não é texto");
        fs::File::options().write(true).open(&arquivo).unwrap().set_len(MAX_BUILD_BYTES + 1).unwrap();
        assert_eq!(read_build(&arquivo), Err(ReadError::TooBig));
    }

    fn lugares(mesa: &Mesa) -> Places {
        Places { home: mesa.0.clone(), data: mesa.0.join("data"), documents: mesa.0.join("Docs"), windows: false }
    }

    fn texto(path: &Path) -> String {
        path.display().to_string()
    }

    #[test]
    fn a_pasta_escolhida_aceita_o_caminho_como_o_jogador_cola() {
        let mesa = Mesa::nova("escolhe");
        let lugares = lugares(&mesa);
        let pob = mesa.0.join("Meu PoB");
        let builds = pob.join("userdata/Path of Building (PoE2)/Builds");
        escrever(&pob.join("Launch.lua"), "-- PoB2", 0);
        escrever(&pob.join("manifest.xml"), "<PoBVersion><Version number=\"0.23.1\"/>", 0);
        fs::create_dir_all(&builds).unwrap();
        for jeito in [
            texto(&pob),
            format!("  \"{}\"  ", texto(&pob)),
            format!("'{}'", texto(&pob)),
            "~/Meu PoB".to_owned(),
            format!("file://{}", texto(&pob).replace(' ', "%20")),
            texto(&pob.join("Launch.lua")),
        ] {
            let achado = install_at(&jeito, &lugares).unwrap_or_else(|err| panic!("{jeito}: {err:?}"));
            assert_eq!((achado.kind, &achado.program, &achado.builds), (PobKind::Chosen, &pob, &builds), "{jeito}");
            assert_eq!(achado.version.as_deref(), Some("0.23.1"));
        }
        assert_eq!(install_at("Meu PoB", &lugares), Err(PickError::Relative), "sem a raiz");
        assert_eq!(install_at(&texto(&mesa.0.join("sumiu")), &lugares), Err(PickError::NotFound));
        assert_eq!(install_at(&texto(&mesa.0), &lugares), Err(PickError::NotPob), "pasta sem a Launch.lua");
    }

    #[test]
    fn a_pasta_das_builds_segue_a_regra_do_pob2() {
        let mesa = Mesa::nova("regra");
        let lugares = lugares(&mesa);
        let builds = |pasta: &Path| install_at(&texto(pasta), &lugares).unwrap().builds;
        // Portátil: as builds ficam na própria pasta.
        let portatil = mesa.0.join("portatil");
        escrever(&portatil.join("Launch.lua"), "", 0);
        fs::create_dir_all(portatil.join("Builds")).unwrap();
        assert_eq!(builds(&portatil), portatil.join("Builds"));
        // Código-fonte (`git clone`): a Launch.lua em `src/`.
        let fonte = mesa.0.join("PathOfBuilding-PoE2");
        escrever(&fonte.join("src/Launch.lua"), "", 0);
        assert_eq!(install_at(&texto(&fonte), &lugares).unwrap().program, fonte.join("src"));
        assert_eq!(builds(&fonte), fonte.join("src/userdata/Path of Building (PoE2)/Builds"), "nenhuma existe ainda");
        // O oficial fora do `AppData`: as builds nos Documentos do jogador.
        let solto = mesa.0.join("Programas/PoB2");
        escrever(&solto.join("Launch.lua"), "", 0);
        let documentos = mesa.0.join("Docs/Path of Building (PoE2)/Builds");
        fs::create_dir_all(&documentos).unwrap();
        assert_eq!(builds(&solto), documentos);
        // O oficial num Wine/Proton: os Documentos do usuário do `AppData`, antes dos do sistema.
        let usuario = mesa.0.join("drive_c/users/steamuser");
        let oficial = usuario.join("AppData/Roaming/Path of Building Community (PoE2)");
        escrever(&oficial.join("Launch.lua"), "", 0);
        fs::create_dir_all(usuario.join("Documents/Path of Building (PoE2)/Builds")).unwrap();
        assert_eq!(builds(&oficial), usuario.join("Documents/Path of Building (PoE2)/Builds"));
    }

    #[test]
    fn o_caminho_colado_e_limpo() {
        let casa = Path::new("/home/x");
        assert_eq!(normalize("file:///C:/Users/x/Meu%20PoB", casa), Path::new("C:/Users/x/Meu PoB"), "o do Windows");
        assert_eq!(normalize("file://localhost/opt/pob", casa), Path::new("/opt/pob"));
        assert_eq!(normalize(" ~ ", casa), casa);
        assert_eq!(normalize("~\\PoB", casa), casa.join("PoB"));
        assert_eq!(normalize("\"\"", casa), Path::new(""));
        assert_eq!(percent_decode("a%2"), "a%2", "sequência quebrada fica");
        assert_eq!(percent_decode("%zz%C3%A7"), "%zzç");
        assert_eq!(percent_decode("%FF"), "%FF", "o que não vira UTF-8 fica como estava");
    }

    /// Com o PoB2 desta máquina: `GDE_POB_BUILD=<build.xml> cargo test -p gde-platform pob -- --ignored`. Lê só a build
    /// apontada; não toca no resto da instalação.
    #[test]
    #[ignore = "precisa de uma build de verdade em GDE_POB_BUILD"]
    fn le_uma_build_de_verdade() {
        let caminho = std::env::var_os("GDE_POB_BUILD").expect("GDE_POB_BUILD");
        let texto = read_build(Path::new(&caminho)).unwrap();
        let build = gde_core::pob::BuildSummary::parse(&texto).unwrap();
        println!("{} · {} · {}", build.class, build.ascendancy, build.level);
        println!("vida {:?} · escudo {:?} · EHP {:?}", build.player("Life"), build.player("EnergyShield"), build.player("TotalEHP"));
        println!("DPS {:?}", build.dps());
        assert!(!build.class.is_empty());
    }
}
