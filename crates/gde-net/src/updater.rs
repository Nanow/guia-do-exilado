//! O atualizador — porte de `electron/updater.cjs`.
//!
//! Lê a última Release do GitHub e decide pelo jeito como o app foi instalado ([`Install`]):
//!
//! - **AppImage** se atualiza no lugar: baixa o novo ao lado do atual, confere **tamanho e SHA-256** (o `digest` que
//!   o próprio GitHub informa para cada arquivo; sem ele a atualização é recusada, como no app em Electron), marca
//!   como executável, troca pelo atual com um `rename` (atômico na mesma pasta) e reabre;
//! - **`.deb`/`.rpm`** só avisam: quem atualiza é o gerenciador de pacotes;
//! - no Windows, o **portátil** e o **instalado** baixam o `-portatil.exe` da Release (o mesmo programa nos dois: o
//!   instalador só põe o `.exe` numa pasta do jogador e cria os atalhos), conferem do mesmo jeito e trocam o `.exe` em
//!   uso: o Windows não deixa gravar por cima dele, mas deixa renomeá-lo ([`replace_running`]);
//! - **binário solto** (`cargo run`, cópia avulsa no Linux) só verifica.
//!
//! **Os nomes dos arquivos na Release** (decididos na revisão para o Windows, 03/12/2026), que é por onde cada sistema acha
//! o seu: `Guia_do_Exilado-<versão>-<arquitetura>.AppImage`, `guia-do-exilado-<versão>-linux-<arquitetura>.tar.gz`, o `.deb`
//! e o `.rpm` (o `cargo xtask pacotes`), `Guia-do-Exilado-<versão>-portatil.exe` e `Guia-do-Exilado-<versão>-instalador.exe`.
//! Os dois do Windows terminam como os da 0.6.0 (`portatil.exe`, `instalador.exe`).
//!
//! O endereço do repositório é endereço de serviço (`docs/MIGRACAO_RUST.md`, "Fora do escopo"): o jogador nunca o vê
//! nem o clica. Tudo sai por uma lista fechada de hosts, inclusive cada salto de redirecionamento do download.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{NetError, NetErrorKind};
use crate::http::{host_allowed, Reply, Request, Transport, Ureq};

/// O repositório das Releases.
const REPO: &str = "Nanow/guia-do-exilado";
/// A página do projeto no GitHub, que a Ajuda abre no navegador. É o único endereço do projeto que o app mostra
/// (decisão do mantenedor de 07/12/2026), e o repositório é o mesmo das Releases.
pub const PROJECT_PAGE: &str = "https://github.com/Nanow/guia-do-exilado";
/// A API do GitHub, o site (de onde sai o endereço de download) e os dois hosts para onde o GitHub redireciona os
/// arquivos (o de hoje, conferido em 02/12/2026, e o anterior).
pub const ALLOWED_HOSTS: &[&str] =
    &["api.github.com", "github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
/// O nome do pacote `.deb`/`.rpm`.
const PACKAGE: &str = "guia-do-exilado";
/// Tempo máximo da consulta à API.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// Tempo máximo do download inteiro (o AppImage tem dezenas de MB).
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Saltos de redirecionamento aceitos no download.
const MAX_HOPS: usize = 5;

/// O que deu errado ao atualizar. A frase vem do dicionário (`update.err.*`); erro de rede usa o `net.err.*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Net(NetError),
    /// A Release não tem o arquivo deste tipo de instalação.
    NoAsset,
    /// Não deu para gravar ao lado do app (pasta sem permissão, disco cheio).
    Disk,
    /// Esta instalação não se atualiza sozinha (pacote ou binário solto).
    NotSelfUpdating,
    /// A troca do `.exe` parou no meio: o novo não tomou o lugar e o antigo não conseguiu voltar. Os dois ficaram ao lado
    /// (`<nome>.part` e `<nome>.old`), nada foi apagado.
    Broken,
}

impl UpdateError {
    /// A chave do dicionário. Para [`UpdateError::Net`], a do erro de rede.
    pub const fn key(&self) -> &'static str {
        match self {
            Self::Net(err) => err.key(),
            Self::NoAsset => "update.err.noAsset",
            Self::Disk => "update.err.disk",
            Self::NotSelfUpdating => "update.err.manual",
            Self::Broken => "update.err.broken",
        }
    }
}

impl From<NetError> for UpdateError {
    fn from(err: NetError) -> Self {
        Self::Net(err)
    }
}

/// `v0.6.5` → `[0, 6, 5]`. Pedaço que não é número vale 0 (como o `parseInt(n) || 0`).
pub fn parse_version(version: &str) -> [u64; 3] {
    let trimmed = version.trim();
    let trimmed = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    let mut parts = trimmed.split(['.', '-']).map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u64>().unwrap_or(0)
    });
    [parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0)]
}

/// `latest` é mais nova que `current`?
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

/// Um arquivo da Release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// O SHA-256 em hexadecimal minúsculo, do `digest: "sha256:..."` do GitHub. `None` quando a Release não informa.
    pub sha256: Option<String>,
    pub url: String,
}

/// A última Release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Sem o `v` da etiqueta.
    pub version: String,
    /// As novidades (o corpo da Release), cortadas em 4 000 letras como no app em Electron.
    pub notes: String,
    pub assets: Vec<Asset>,
}

/// A resposta de `/repos/<repo>/releases/latest`.
pub fn parse_release(json: &Value) -> Option<Release> {
    let tag = json["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix(['v', 'V']).unwrap_or(tag).to_owned();
    let notes: String = json["body"].as_str().unwrap_or_default().chars().take(4000).collect();
    let assets = json["assets"]
        .as_array()
        .map(|assets| {
            assets
                .iter()
                .filter_map(|asset| {
                    let sha256 = asset["digest"]
                        .as_str()
                        .and_then(|digest| digest.strip_prefix("sha256:"))
                        .map(str::to_ascii_lowercase)
                        .filter(|hex| hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()));
                    Some(Asset {
                        name: asset["name"].as_str()?.to_owned(),
                        size: asset["size"].as_u64().unwrap_or(0),
                        sha256,
                        url: asset["browser_download_url"].as_str()?.to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Release { version, notes, assets })
}

/// O gerenciador de pacotes que instalou o app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Deb,
    Rpm,
}

/// O desinstalador que o instalador do Windows deixa ao lado do `.exe` (`empacotamento/windows/instalador.nsi`): é por
/// ele que o app sabe que foi instalado, e não copiado.
pub const WINDOWS_UNINSTALLER: &str = "desinstalar.exe";

/// O argumento com que o app reabre depois de se atualizar: o novo espera o antigo soltar a instância única antes de
/// abrir (quem espera é o `gde-ui`, ao pegar a instância).
pub const AFTER_UPDATE: &str = "--depois-de-atualizar";

/// Como o app foi instalado — o que decide se ele se atualiza sozinho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Install {
    /// Um AppImage: o caminho é o do arquivo `.AppImage` (o `$APPIMAGE`), que é trocado no lugar.
    AppImage(PathBuf),
    /// Instalado por pacote do sistema: só avisa que há versão nova.
    Package(PackageKind),
    /// Windows: o `.exe` avulso (o `-portatil.exe` da Release), trocado no lugar.
    Portable(PathBuf),
    /// Windows: posto pelo instalador (com o [`WINDOWS_UNINSTALLER`] ao lado). A instalação é por usuário, numa pasta
    /// dele, e o `.exe` é trocado no lugar, como o portátil.
    Installed(PathBuf),
    /// `cargo run` ou binário avulso: só verifica.
    Loose,
}

impl Install {
    /// A chave do dicionário com o nome do tipo de instalação.
    pub const fn key(&self) -> &'static str {
        match self {
            Self::AppImage(_) => "update.kind.appimage",
            Self::Package(_) => "update.kind.package",
            Self::Portable(_) => "update.kind.portable",
            Self::Installed(_) => "update.kind.installed",
            Self::Loose => "update.kind.dev",
        }
    }

    /// A chave do dicionário que explica como esta instalação se atualiza.
    pub const fn how(&self) -> &'static str {
        match self {
            Self::AppImage(_) => "update.how.appimage",
            Self::Package(_) => "update.how.package",
            Self::Portable(_) => "update.how.portable",
            Self::Installed(_) => "update.how.installed",
            Self::Loose => "update.how.loose",
        }
    }

    /// Esta instalação baixa e troca a versão sozinha?
    pub const fn self_updating(&self) -> bool {
        self.target().is_some()
    }

    /// O arquivo que a atualização troca: o AppImage ou o `.exe`.
    pub const fn target(&self) -> Option<&PathBuf> {
        match self {
            Self::AppImage(path) | Self::Portable(path) | Self::Installed(path) => Some(path),
            Self::Package(_) | Self::Loose => None,
        }
    }

    /// O tipo desta instalação, lido do ambiente e do sistema.
    pub fn current() -> Self {
        let exe = std::env::current_exe().ok();
        if cfg!(windows) {
            let uninstaller = exe.as_deref().and_then(Path::parent).is_some_and(|dir| dir.join(WINDOWS_UNINSTALLER).is_file());
            return detect_windows(exe.as_deref(), uninstaller);
        }
        let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
        let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
        let dpkg = Path::new("/var/lib/dpkg/info").join(format!("{PACKAGE}.list")).exists();
        detect(appimage.as_deref(), appdir.as_deref(), exe.as_deref(), dpkg)
    }
}

/// O tipo de instalação no Windows, sem olhar o sistema (testável): o `.exe` compilado num projeto (`target\debug`,
/// `target\release`, com ou sem o alvo no meio) é solto; com o desinstalador ao lado, instalado; o resto, portátil.
pub fn detect_windows(exe: Option<&Path>, uninstaller_beside: bool) -> Install {
    let Some(exe) = exe else { return Install::Loose };
    // As pastas pelo texto, com as duas barras: assim a regra também se testa fora do Windows.
    let text = exe.to_string_lossy();
    let folders: Vec<&str> = text.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    let folders = folders.split_last().map_or(&[][..], |(_, folders)| folders);
    let built = folders.last().is_some_and(|name| name.eq_ignore_ascii_case("debug") || name.eq_ignore_ascii_case("release"));
    if built && folders.iter().any(|name| name.eq_ignore_ascii_case("target")) {
        return Install::Loose;
    }
    if uninstaller_beside {
        Install::Installed(exe.to_path_buf())
    } else {
        Install::Portable(exe.to_path_buf())
    }
}

/// O tipo de instalação no Linux, sem olhar o sistema (testável).
///
/// - AppImage: o `$APPIMAGE` (caminho absoluto do arquivo) e o executável **dentro** do `$APPDIR` em que o AppImage
///   se montou — um `$APPIMAGE` herdado de outro programa não conta;
/// - pacote: o executável em `/usr` (fora de `/usr/local`) ou `/opt`; `.deb` quando o `dpkg` conhece o pacote;
/// - o resto é binário solto.
pub fn detect(appimage: Option<&Path>, appdir: Option<&Path>, exe: Option<&Path>, dpkg_knows: bool) -> Install {
    if let (Some(appimage), Some(appdir), Some(exe)) = (appimage, appdir, exe) {
        if appimage.is_absolute() && appdir.is_absolute() && exe.starts_with(appdir) {
            return Install::AppImage(appimage.to_path_buf());
        }
    }
    if let Some(exe) = exe {
        let system = (exe.starts_with("/usr") && !exe.starts_with("/usr/local")) || exe.starts_with("/opt");
        if system {
            return Install::Package(if dpkg_knows { PackageKind::Deb } else { PackageKind::Rpm });
        }
    }
    Install::Loose
}

/// O arquivo desta instalação na Release: o AppImage no Linux, o `-portatil.exe` no Windows (o instalado também: é o
/// mesmo programa). `None` para quem não se atualiza sozinho.
pub fn pick_asset<'r>(assets: &'r [Asset], install: &Install, arch: &str) -> Option<&'r Asset> {
    match install {
        Install::AppImage(_) => pick_by_ending(assets, ".appimage", arch),
        Install::Portable(_) | Install::Installed(_) => pick_by_ending(assets, "portatil.exe", arch),
        Install::Package(_) | Install::Loose => None,
    }
}

/// O AppImage desta máquina na Release: termina em `.AppImage`; com mais de um, o da arquitetura.
pub fn pick_appimage<'r>(assets: &'r [Asset], arch: &str) -> Option<&'r Asset> {
    pick_by_ending(assets, ".appimage", arch)
}

/// O arquivo cujo nome termina em `ending` (sem diferença de maiúsculas); com mais de um, o da arquitetura.
fn pick_by_ending<'r>(assets: &'r [Asset], ending: &str, arch: &str) -> Option<&'r Asset> {
    let images: Vec<&Asset> = assets.iter().filter(|asset| asset.name.to_lowercase().ends_with(ending)).collect();
    let marks: &[&str] = match arch {
        "x86_64" => &["x86_64", "amd64", "x64"],
        "aarch64" => &["aarch64", "arm64"],
        _ => &[],
    };
    images
        .iter()
        .find(|asset| {
            let name = asset.name.to_lowercase();
            marks.iter().any(|mark| name.contains(mark))
        })
        .or_else(|| (images.len() == 1).then(|| &images[0]))
        .copied()
}

/// Copia `reader` para `dest` conferindo o tamanho e o SHA-256. Arquivo que não confere é apagado.
/// `progress` recebe os bytes já gravados.
pub fn save_verified(
    mut reader: impl Read,
    dest: &Path,
    size: u64,
    sha256: &str,
    mut progress: impl FnMut(u64),
) -> Result<(), UpdateError> {
    let result = (|| {
        let mut file = std::fs::File::create(dest).map_err(|_| UpdateError::Disk)?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0_u8; 64 * 1024];
        let mut done: u64 = 0;
        loop {
            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(UpdateError::Net(NetError::new(NetErrorKind::Offline))),
            };
            let chunk = &buffer[..read];
            hash.update(chunk);
            file.write_all(chunk).map_err(|_| UpdateError::Disk)?;
            done += read as u64;
            // Mais bytes que o anunciado: nem adianta seguir.
            if size > 0 && done > size {
                return Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
            }
            progress(done);
        }
        file.sync_all().map_err(|_| UpdateError::Disk)?;
        if done != size {
            return Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        }
        let got: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if got != sha256.to_ascii_lowercase() {
            return Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

/// Troca o AppImage pelo arquivo conferido: executável e `rename` na mesma pasta (ou fica o antigo inteiro, ou o
/// novo inteiro).
pub fn replace(verified: &Path, target: &Path) -> Result<(), UpdateError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(verified, std::fs::Permissions::from_mode(0o755)).map_err(|_| UpdateError::Disk)?;
    }
    std::fs::rename(verified, target).map_err(|_| {
        let _ = std::fs::remove_file(verified);
        UpdateError::Disk
    })
}

/// O nome que o `.exe` em uso ganha durante a troca ([`replace_running`]).
pub fn old_path(target: &Path) -> PathBuf {
    let mut old = target.as_os_str().to_owned();
    old.push(".old");
    PathBuf::from(old)
}

/// Troca o `.exe` em uso pelo arquivo conferido. O Windows não deixa gravar por cima de um executável aberto, mas deixa
/// renomeá-lo: o atual vira `<nome>.old`, o novo toma o nome, e o `.old` é apagado na abertura seguinte
/// ([`clean_old`]). Se o segundo passo falha, o atual volta ao nome dele; se nem isso der, nada é apagado
/// ([`UpdateError::Broken`]). Cada passo tenta de novo por um instante (antivírus segurando o arquivo).
pub fn replace_running(verified: &Path, target: &Path) -> Result<(), UpdateError> {
    swap(verified, target, &mut |from, to| retry(SWAP_TRIES, SWAP_PAUSE, || std::fs::rename(from, to)))
}

/// Quantas vezes, e com que espera, cada passo da troca tenta de novo. No Windows, o antivírus ou o OneDrive seguram o
/// arquivo recém-gravado por um instante; um segundo inteiro cobre o caso comum sem deixar o jogador esperando.
const SWAP_TRIES: u32 = 5;
const SWAP_PAUSE: Duration = Duration::from_millis(200);

/// Os passos de [`replace_running`], com o `rename` vindo de fora (os testes simulam o que o Windows recusa).
fn swap(
    verified: &Path,
    target: &Path,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), UpdateError> {
    let old = old_path(target);
    // Sobra de uma troca anterior que não chegou a ser apagada (o app antigo ainda aberto, por exemplo).
    let _ = std::fs::remove_file(&old);
    if rename(target, &old).is_err() {
        // Nada mudou de lugar: o novo é baixado de novo na próxima vez.
        let _ = std::fs::remove_file(verified);
        return Err(UpdateError::Disk);
    }
    if rename(verified, target).is_ok() {
        return Ok(());
    }
    if rename(&old, target).is_err() {
        // Sem executável no lugar: o novo (já conferido) e o antigo ficam ao lado, para o jogador ainda ter os dois.
        return Err(UpdateError::Broken);
    }
    let _ = std::fs::remove_file(verified);
    Err(UpdateError::Disk)
}

/// Repete `step` até dar certo, no máximo `tries` vezes, com `pause` entre uma e outra. O que não existe desiste na hora.
fn retry(tries: u32, pause: Duration, mut step: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut result = step();
    for _ in 1..tries {
        match &result {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                std::thread::sleep(pause);
                result = step();
            }
            _ => break,
        }
    }
    result
}

/// Apaga o `.exe` antigo que a troca deixou. Sem `.old`, nada acontece.
pub fn clean_old(target: &Path) {
    let _ = std::fs::remove_file(old_path(target));
}

/// Abre de novo o app em Electronizado, com [`AFTER_UPDATE`]: o novo espera este processo soltar a instância única e só
/// então abre. Os argumentos vão separados, sem passar por texto de comando nem por shell.
pub fn relaunch(target: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    Command::new(target)
        .arg(AFTER_UPDATE)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Um salto do download: o endereço seguinte (redirecionamento) ou o corpo, para ler aos pedaços.
pub enum Hop {
    Redirect(String),
    Body(Box<dyn Read + Send>),
}

/// Quem busca um arquivo grande. Não segue redirecionamento sozinho: quem segue é [`follow`], conferindo o host.
pub trait Fetch: Send + Sync {
    fn get(&self, url: &str) -> Result<Hop, NetError>;
}

impl Fetch for Ureq {
    fn get(&self, url: &str) -> Result<Hop, NetError> {
        let reply = self.agent().get(url).call().map_err(|_| NetError::new(NetErrorKind::Offline))?;
        let status = reply.status().as_u16();
        if (300..400).contains(&status) {
            let next = reply
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .ok_or(NetError::new(NetErrorKind::Status(status)))?;
            return Ok(Hop::Redirect(next.to_owned()));
        }
        if !(200..300).contains(&status) {
            return Err(NetError::new(NetErrorKind::Status(status)));
        }
        Ok(Hop::Body(Box::new(reply.into_body().into_reader())))
    }
}

/// Segue os redirecionamentos até o corpo, conferindo **cada** host na lista fechada; no máximo 5 saltos.
pub fn follow(fetch: &dyn Fetch, url: &str) -> Result<Box<dyn Read + Send>, NetError> {
    let mut url = url.to_owned();
    for _ in 0..MAX_HOPS {
        if !host_allowed(&url, ALLOWED_HOSTS) {
            return Err(NetError::new(NetErrorKind::HostNotAllowed));
        }
        match fetch.get(&url)? {
            Hop::Redirect(next) => url = next,
            Hop::Body(body) => return Ok(body),
        }
    }
    // Redirecionamento sem fim.
    Err(NetError::new(NetErrorKind::Status(310)))
}

/// O atualizador.
pub struct Updater {
    transport: Box<dyn Transport>,
    /// O download lê o corpo aos pedaços: precisa de mais que o [`Transport`].
    download: Option<Box<dyn Fetch>>,
    current: String,
    install: Install,
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater").field("current", &self.current).field("install", &self.install).finish_non_exhaustive()
    }
}

impl Updater {
    /// O atualizador do app, na versão `version`, com o tipo de instalação desta máquina. No Windows, apaga o `.exe`
    /// antigo que uma atualização tenha deixado ([`clean_old`]).
    pub fn new(version: &str) -> Self {
        let agent = crate::trade::user_agent(version);
        let install = Install::current();
        if let Install::Portable(exe) | Install::Installed(exe) = &install {
            clean_old(exe);
        }
        Self {
            transport: Box::new(Ureq::new(&agent, CHECK_TIMEOUT)),
            download: Some(Box::new(Ureq::new(&agent, DOWNLOAD_TIMEOUT))),
            current: version.to_owned(),
            install,
        }
    }

    /// Com outro transporte e outro tipo de instalação (os testes). Sem download.
    pub fn with_transport(transport: Box<dyn Transport>, version: &str, install: Install) -> Self {
        Self { transport, download: None, current: version.to_owned(), install }
    }

    /// Troca quem baixa o arquivo (os testes).
    pub fn with_fetch(mut self, fetch: Box<dyn Fetch>) -> Self {
        self.download = Some(fetch);
        self
    }

    /// Um atualizador que nunca sai da máquina, como binário solto. Para os testes.
    pub fn offline(version: &str) -> Self {
        Self::with_transport(Box::new(crate::http::NoNetwork), version, Install::Loose)
    }

    pub fn current(&self) -> &str {
        &self.current
    }

    pub fn install(&self) -> &Install {
        &self.install
    }

    /// A última Release, quando ela é mais nova que esta versão. `Ok(None)`: em dia (ou o repositório ainda não
    /// tem Release).
    pub fn check(&self) -> Result<Option<Release>, UpdateError> {
        let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let request = Request { accept: "application/vnd.github+json", ..Request::get(url) };
        let reply = self.send(&request)?;
        if reply.status == 404 {
            return Ok(None);
        }
        if reply.status == 403 || reply.status == 429 {
            return Err(NetError::new(NetErrorKind::Forbidden).into());
        }
        if !(200..300).contains(&reply.status) {
            return Err(NetError::new(NetErrorKind::Status(reply.status)).into());
        }
        let json: Value = serde_json::from_slice(&reply.body).map_err(|_| NetError::new(NetErrorKind::Parse))?;
        let release = parse_release(&json).ok_or(NetError::new(NetErrorKind::Parse))?;
        Ok(is_newer(&release.version, &self.current).then_some(release))
    }

    fn send(&self, request: &Request) -> Result<Reply, NetError> {
        if !host_allowed(&request.url, ALLOWED_HOSTS) {
            return Err(NetError::new(NetErrorKind::HostNotAllowed));
        }
        self.transport.send(request)
    }

    /// O arquivo que esta instalação baixaria, já conferido: precisa ter o SHA-256.
    pub fn asset<'r>(&self, release: &'r Release) -> Result<&'r Asset, UpdateError> {
        if !self.install.self_updating() {
            return Err(UpdateError::NotSelfUpdating);
        }
        let asset = pick_asset(&release.assets, &self.install, std::env::consts::ARCH).ok_or(UpdateError::NoAsset)?;
        // Sem o SHA-256 informado pelo GitHub não há como saber se o arquivo é o publicado: recusa antes de baixar.
        if asset.sha256.is_none() || asset.size == 0 {
            return Err(NetError::new(NetErrorKind::Integrity).into());
        }
        Ok(asset)
    }

    /// Baixa, confere e troca o AppImage ou o `.exe`. Devolve o caminho dele (o mesmo de antes, já com a versão nova).
    /// `progress` recebe a fração baixada, de 0 a 1.
    pub fn download_and_replace(&self, release: &Release, mut progress: impl FnMut(f32)) -> Result<PathBuf, UpdateError> {
        let Some(target) = self.install.target() else { return Err(UpdateError::NotSelfUpdating) };
        let asset = self.asset(release)?;
        let sha256 = asset.sha256.as_deref().unwrap_or_default();
        let fetch = self.download.as_deref().ok_or(NetError::new(NetErrorKind::NotReady))?;
        let reader = follow(fetch, &asset.url)?;
        // Ao lado do arquivo em uso, para o `rename` final ser na mesma pasta (e por isso atômico).
        let mut part = target.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let size = asset.size;
        save_verified(reader, &part, size, sha256, |done| progress(done as f32 / size as f32))?;
        match self.install {
            Install::AppImage(_) => replace(&part, target)?,
            _ => replace_running(&part, target)?,
        }
        Ok(target.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn versoes() {
        assert_eq!(parse_version("v0.6.5"), [0, 6, 5]);
        assert_eq!(parse_version("1.2"), [1, 2, 0]);
        assert_eq!(parse_version("1.2.3-beta.4"), [1, 2, 3]);
        assert_eq!(parse_version("lixo"), [0, 0, 0]);
        assert!(is_newer("0.6.5", "0.6.0"));
        assert!(is_newer("v0.10.0", "0.9.9"), "número, não texto");
        assert!(!is_newer("0.6.0", "0.6.0"));
        assert!(!is_newer("0.5.9", "0.6.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
    }

    const RELEASE: &str = r#"{"tag_name":"v0.7.0","html_url":"https://github.com/x","body":"Novidades",
      "assets":[
        {"name":"Guia-do-Exilado-0.7.0-instalador.exe","size":10,"digest":"sha256:8158ACE6E1720DB1457162BD3542AE314E2C8E9F820F49495EF6756E63913880","browser_download_url":"https://github.com/a/b/releases/download/v0.7.0/x.exe"},
        {"name":"Guia-do-Exilado-0.7.0-x86_64.AppImage","size":5,"digest":"sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","browser_download_url":"https://github.com/a/b/releases/download/v0.7.0/y.AppImage"},
        {"name":"sem-digest.AppImage","size":5,"browser_download_url":"https://github.com/z"},
        {"name":"Guia-do-Exilado-0.7.0-portatil.exe","size":5,"digest":"sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","browser_download_url":"https://github.com/a/b/releases/download/v0.7.0/z.exe"}]}"#;

    #[test]
    fn a_release_do_github() {
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        assert_eq!(release.version, "0.7.0");
        assert_eq!(release.notes, "Novidades");
        assert_eq!(release.assets.len(), 4);
        assert_eq!(
            release.assets[0].sha256.as_deref(),
            Some("8158ace6e1720db1457162bd3542ae314e2c8e9f820f49495ef6756e63913880"),
            "o hash vai em minúsculas"
        );
        assert_eq!(release.assets[2].sha256, None);
        assert!(parse_release(&serde_json::json!({"message":"Not Found"})).is_none());
    }

    #[test]
    fn escolhe_o_appimage_da_arquitetura() {
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        assert_eq!(pick_appimage(&release.assets, "x86_64").map(|a| a.name.as_str()), Some("Guia-do-Exilado-0.7.0-x86_64.AppImage"));
        // Sem nenhum da arquitetura e mais de um AppImage: não adivinha.
        assert_eq!(pick_appimage(&release.assets, "riscv64"), None);
        let um = [release.assets[1].clone()];
        assert!(pick_appimage(&um, "riscv64").is_some(), "um só AppImage serve");
        assert_eq!(pick_appimage(&release.assets[..1], "x86_64"), None, "só o EXE não serve");
    }

    /// Cada sistema acha o seu arquivo: o Windows, o portátil (também quando instalado: é o mesmo programa), nunca o
    /// instalador; quem não se atualiza sozinho não escolhe nada.
    #[test]
    fn escolhe_o_arquivo_de_cada_instalacao() {
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        let nome = |install: Install| pick_asset(&release.assets, &install, "x86_64").map(|a| a.name.clone());
        let exe = PathBuf::from("C:/Jogos/Guia/guia-do-exilado.exe");
        assert_eq!(nome(Install::Portable(exe.clone())).as_deref(), Some("Guia-do-Exilado-0.7.0-portatil.exe"));
        assert_eq!(nome(Install::Installed(exe)).as_deref(), Some("Guia-do-Exilado-0.7.0-portatil.exe"));
        assert_eq!(nome(Install::AppImage(PathBuf::from("/x.AppImage"))).as_deref(), Some("Guia-do-Exilado-0.7.0-x86_64.AppImage"));
        assert_eq!(nome(Install::Package(PackageKind::Deb)), None);
        assert_eq!(nome(Install::Loose), None);
        let so_instalador = [release.assets[0].clone()];
        assert_eq!(pick_asset(&so_instalador, &Install::Portable(PathBuf::from("x.exe")), "x86_64"), None);
    }

    #[test]
    fn o_tipo_de_instalacao_no_windows() {
        let p = |s: &str| PathBuf::from(s);
        let exe = p(r"C:\Users\x\AppData\Local\Programs\Guia do Exilado\guia-do-exilado.exe");
        assert_eq!(detect_windows(Some(&exe), true), Install::Installed(exe.clone()));
        assert_eq!(detect_windows(Some(&exe), false), Install::Portable(exe));
        let baixado = p(r"D:\Downloads\Guia-do-Exilado-0.8.0-portatil.exe");
        assert_eq!(detect_windows(Some(&baixado), false), Install::Portable(baixado));
        for compilado in [
            r"C:\src\guia-do-exilado\target\debug\guia-do-exilado.exe",
            r"C:\src\guia-do-exilado\target\release\guia-do-exilado.exe",
            r"C:\src\guia-do-exilado\target\x86_64-pc-windows-msvc\release\guia-do-exilado.exe",
            "/home/x/gde/target/x86_64-pc-windows-gnu/debug/guia-do-exilado.exe",
        ] {
            assert_eq!(detect_windows(Some(&p(compilado)), false), Install::Loose, "{compilado}");
        }
        // Uma pasta chamada `release` fora de um `target` não faz do portátil um binário compilado.
        let solto = p(r"D:\release\guia-do-exilado.exe");
        assert_eq!(detect_windows(Some(&solto), false), Install::Portable(solto));
        assert_eq!(detect_windows(None, false), Install::Loose);
    }

    #[test]
    fn cada_instalacao_explica_como_se_atualiza() {
        let exe = PathBuf::from("x.exe");
        for (install, sozinho) in [
            (Install::AppImage(exe.clone()), true),
            (Install::Portable(exe.clone()), true),
            (Install::Installed(exe), true),
            (Install::Package(PackageKind::Rpm), false),
            (Install::Loose, false),
        ] {
            assert_eq!(install.self_updating(), sozinho, "{install:?}");
            assert!(install.how().starts_with("update.how."), "{install:?}");
            assert!(install.key().starts_with("update.kind."), "{install:?}");
        }
    }

    /// Os caminhos do Linux (`/home/...`) só são absolutos fora do Windows, e lá quem decide é o `detect_windows`.
    #[cfg(unix)]
    #[test]
    fn o_tipo_de_instalacao() {
        let p = |s: &str| PathBuf::from(s);
        let image = p("/home/x/Apps/Guia.AppImage");
        assert_eq!(
            detect(Some(&image), Some(&p("/tmp/.mount_GuiaAb12")), Some(&p("/tmp/.mount_GuiaAb12/usr/bin/guia-do-exilado")), false),
            Install::AppImage(image.clone())
        );
        // `$APPIMAGE` herdado de outro programa: o executável não está no `$APPDIR`.
        assert_eq!(detect(Some(&image), Some(&p("/tmp/.mount_Outro")), Some(&p("/usr/bin/guia-do-exilado")), true), Install::Package(PackageKind::Deb));
        assert_eq!(detect(None, None, Some(&p("/usr/bin/guia-do-exilado")), false), Install::Package(PackageKind::Rpm));
        assert_eq!(detect(None, None, Some(&p("/opt/guia/guia-do-exilado")), true), Install::Package(PackageKind::Deb));
        assert_eq!(detect(None, None, Some(&p("/usr/local/bin/guia-do-exilado")), false), Install::Loose);
        assert_eq!(detect(None, None, Some(&p("/home/x/gde-rust/target/debug/guia-do-exilado")), false), Install::Loose);
        assert_eq!(detect(Some(&p("relativo.AppImage")), Some(&p("/tmp/m")), Some(&p("/tmp/m/x")), false), Install::Loose);
        assert_eq!(detect(None, None, None, false), Install::Loose);
    }

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-atualizador-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// SHA-256 de "hello".
    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn confere_tamanho_e_sha256() {
        let dir = pasta("confere");
        let dest = dir.join("novo.part");
        let mut seen = Vec::new();
        save_verified(&b"hello"[..], &dest, 5, HELLO, |done| seen.push(done)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
        assert_eq!(seen.last(), Some(&5));
        // Hash em maiúsculas também vale.
        save_verified(&b"hello"[..], &dest, 5, &HELLO.to_uppercase(), |_| {}).unwrap();

        let errado = save_verified(&b"hellO"[..], &dest, 5, HELLO, |_| {}).unwrap_err();
        assert_eq!(errado, UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        assert!(!dest.exists(), "o arquivo que não confere é apagado");
        let curto = save_verified(&b"hell"[..], &dest, 5, HELLO, |_| {}).unwrap_err();
        assert_eq!(curto, UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        let longo = save_verified(&b"hello!"[..], &dest, 5, HELLO, |_| {}).unwrap_err();
        assert_eq!(longo, UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn troca_no_lugar_e_marca_como_executavel() {
        let dir = pasta("troca");
        let target = dir.join("Guia.AppImage");
        std::fs::write(&target, b"velho").unwrap();
        let part = dir.join("Guia.AppImage.part");
        std::fs::write(&part, b"novo").unwrap();
        replace(&part, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"novo");
        assert!(!part.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o755);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O `.exe` em uso vira `.old`, o novo toma o nome; o `.old` some na abertura seguinte.
    #[test]
    fn troca_o_exe_em_uso_pelo_nome() {
        let dir = pasta("exe");
        let target = dir.join("guia-do-exilado.exe");
        std::fs::write(&target, b"velho").unwrap();
        let part = dir.join("guia-do-exilado.exe.part");
        std::fs::write(&part, b"novo").unwrap();
        // Sobra de uma troca anterior: vai embora.
        std::fs::write(old_path(&target), b"bem velho").unwrap();
        replace_running(&part, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"novo");
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"velho");
        assert!(!part.exists());
        clean_old(&target);
        assert!(!old_path(&target).exists());
        clean_old(&target);

        // O novo não chega ao lugar (aqui, porque não existe): o atual volta ao nome dele.
        assert_eq!(replace_running(&part, &target).unwrap_err(), UpdateError::Disk);
        assert_eq!(std::fs::read(&target).unwrap(), b"novo");
        assert!(!old_path(&target).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No Windows, o antivírus ou o OneDrive seguram o arquivo recém-gravado por um instante: a troca tenta de novo, e
    /// só o que não existe desiste na hora.
    #[test]
    fn bloqueio_passageiro_e_tentado_de_novo() {
        let mut vezes = 0;
        let ok = retry(5, Duration::ZERO, || {
            vezes += 1;
            if vezes < 3 { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
        });
        assert!(ok.is_ok());
        assert_eq!(vezes, 3);

        let mut vezes = 0;
        let sem_arquivo = retry(5, Duration::ZERO, || {
            vezes += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        });
        assert!(sem_arquivo.is_err());
        assert_eq!(vezes, 1, "o que não existe não passa a existir esperando");
    }

    /// Se o novo não toma o lugar e nem o antigo consegue voltar, nada é apagado: os dois ficam ao lado, e o erro diz
    /// que a troca parou no meio (não "pasta sem permissão").
    #[test]
    fn troca_que_para_no_meio_nao_apaga_nada() {
        let dir = pasta("meio");
        let target = dir.join("guia-do-exilado.exe");
        std::fs::write(&target, b"velho").unwrap();
        let part = dir.join("guia-do-exilado.exe.part");
        std::fs::write(&part, b"novo").unwrap();
        // Só o primeiro passo (o atual vira `.old`) dá certo; o resto, o Windows recusa.
        let mut passo = 0;
        let mut rename = |de: &Path, para: &Path| {
            passo += 1;
            if passo == 1 { std::fs::rename(de, para) } else { Err(io::Error::from(io::ErrorKind::PermissionDenied)) }
        };
        assert_eq!(swap(&part, &target, &mut rename).unwrap_err(), UpdateError::Broken);
        assert_eq!(std::fs::read(&part).unwrap(), b"novo", "o novo, já conferido, fica");
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"velho", "o antigo fica");
        assert_ne!(UpdateError::Broken.key(), UpdateError::Disk.key());
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct Fake {
        reply: Reply,
        asked: Mutex<Vec<String>>,
    }

    impl Transport for Arc<Fake> {
        fn send(&self, request: &Request) -> Result<Reply, NetError> {
            self.asked.lock().unwrap().push(format!("{} {}", request.accept, request.url));
            Ok(self.reply.clone())
        }
    }

    fn updater(status: u16, body: &str, version: &str, install: Install) -> (Updater, Arc<Fake>) {
        let fake = Arc::new(Fake {
            reply: Reply { status, headers: vec![], body: body.as_bytes().to_vec() },
            asked: Mutex::new(Vec::new()),
        });
        (Updater::with_transport(Box::new(Arc::clone(&fake)), version, install), fake)
    }

    #[test]
    fn verifica_a_ultima_release() {
        let (novo, fake) = updater(200, RELEASE, "0.6.0", Install::Loose);
        let release = novo.check().unwrap().unwrap();
        assert_eq!(release.version, "0.7.0");
        assert_eq!(
            fake.asked.lock().unwrap()[0],
            "application/vnd.github+json https://api.github.com/repos/Nanow/guia-do-exilado/releases/latest"
        );
        let (em_dia, _) = updater(200, RELEASE, "0.7.0", Install::Loose);
        assert_eq!(em_dia.check().unwrap(), None);
        let (sem_release, _) = updater(404, "{}", "0.6.0", Install::Loose);
        assert_eq!(sem_release.check().unwrap(), None, "repositório sem Release: em dia");
        let (limite, _) = updater(403, "{}", "0.6.0", Install::Loose);
        assert_eq!(limite.check().unwrap_err(), UpdateError::Net(NetError::new(NetErrorKind::Forbidden)));
        let (quebrado, _) = updater(200, "<html>", "0.6.0", Install::Loose);
        assert_eq!(quebrado.check().unwrap_err(), UpdateError::Net(NetError::new(NetErrorKind::Parse)));
    }

    #[test]
    fn so_o_appimage_baixa_e_sem_sha256_recusa() {
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        let (pacote, _) = updater(200, RELEASE, "0.6.0", Install::Package(PackageKind::Deb));
        assert_eq!(pacote.asset(&release).unwrap_err(), UpdateError::NotSelfUpdating);
        assert_eq!(pacote.download_and_replace(&release, |_| {}).unwrap_err(), UpdateError::NotSelfUpdating);
        let (solto, _) = updater(200, RELEASE, "0.6.0", Install::Loose);
        assert_eq!(solto.asset(&release).unwrap_err(), UpdateError::NotSelfUpdating);
        let (image, _) = updater(200, RELEASE, "0.6.0", Install::AppImage(PathBuf::from("/tmp/x.AppImage")));
        if std::env::consts::ARCH == "x86_64" {
            assert_eq!(image.asset(&release).unwrap().name, "Guia-do-Exilado-0.7.0-x86_64.AppImage");
        }
        let sem_hash = Release { assets: vec![release.assets[2].clone()], ..release.clone() };
        assert_eq!(image.asset(&sem_hash).unwrap_err(), UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        let sem_appimage = Release { assets: vec![release.assets[0].clone()], ..release };
        assert_eq!(image.asset(&sem_appimage).unwrap_err(), UpdateError::NoAsset);
    }

    /// Um download de mentira: cada endereço dá um salto escrito à mão.
    struct Saltos(Vec<(&'static str, Option<&'static str>, &'static [u8])>);

    impl Fetch for Saltos {
        fn get(&self, url: &str) -> Result<Hop, NetError> {
            let (_, next, body) = self.0.iter().find(|(at, ..)| *at == url).ok_or(NetError::new(NetErrorKind::Offline))?;
            Ok(match next {
                Some(next) => Hop::Redirect((*next).to_owned()),
                None => Hop::Body(Box::new(*body)),
            })
        }
    }

    const ASSET: &str = "https://github.com/a/b/releases/download/v0.7.0/y.AppImage";
    const CDN: &str = "https://release-assets.githubusercontent.com/github-production-release-asset/1";

    #[test]
    fn segue_o_redirecionamento_so_para_hosts_da_lista() {
        let bom = Saltos(vec![(ASSET, Some(CDN), b""), (CDN, None, b"hello")]);
        let mut body = String::new();
        follow(&bom, ASSET).unwrap().read_to_string(&mut body).unwrap();
        assert_eq!(body, "hello");
        let fora = Saltos(vec![(ASSET, Some("https://evil.example/x"), b"")]);
        assert_eq!(follow(&fora, ASSET).err().map(|e| e.kind), Some(NetErrorKind::HostNotAllowed));
        let laco = Saltos(vec![(ASSET, Some(ASSET), b"")]);
        assert_eq!(follow(&laco, ASSET).err().map(|e| e.kind), Some(NetErrorKind::Status(310)), "laço sem fim para");
    }

    #[test]
    fn o_appimage_e_trocado_no_lugar() {
        if std::env::consts::ARCH != "x86_64" {
            return;
        }
        let dir = pasta("appimage");
        let target = dir.join("Guia.AppImage");
        std::fs::write(&target, b"velho").unwrap();
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        let (updater, _) = updater(200, RELEASE, "0.6.0", Install::AppImage(target.clone()));
        let updater = updater.with_fetch(Box::new(Saltos(vec![(ASSET, Some(CDN), b""), (CDN, None, b"hello")])));
        let mut seen = Vec::new();
        assert_eq!(updater.download_and_replace(&release, |f| seen.push(f)).unwrap(), target);
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        assert_eq!(seen.last(), Some(&1.0));
        assert!(!dir.join("Guia.AppImage.part").exists());
        // Corpo que não confere: o AppImage antigo fica como estava.
        std::fs::write(&target, b"velho").unwrap();
        let (updater, _) = updater_for(&target);
        let updater = updater.with_fetch(Box::new(Saltos(vec![(ASSET, None, b"hellO")])));
        let err = updater.download_and_replace(&release, |_| {}).unwrap_err();
        assert_eq!(err, UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
        assert_eq!(std::fs::read(&target).unwrap(), b"velho");
        assert!(!dir.join("Guia.AppImage.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_portatil_e_trocado_no_lugar() {
        let dir = pasta("portatil");
        let target = dir.join("guia-do-exilado.exe");
        std::fs::write(&target, b"velho").unwrap();
        let release = parse_release(&serde_json::from_str(RELEASE).unwrap()).unwrap();
        let exe = "https://github.com/a/b/releases/download/v0.7.0/z.exe";
        let (updater, _) = updater(200, RELEASE, "0.6.0", Install::Portable(target.clone()));
        let updater = updater.with_fetch(Box::new(Saltos(vec![(exe, Some(CDN), b""), (CDN, None, b"hello")])));
        assert_eq!(updater.download_and_replace(&release, |_| {}).unwrap(), target);
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"velho", "o antigo fica até a próxima abertura");
        assert!(!dir.join("guia-do-exilado.exe.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn updater_for(target: &Path) -> (Updater, Arc<Fake>) {
        updater(200, RELEASE, "0.6.0", Install::AppImage(target.to_path_buf()))
    }

    /// A página da Ajuda e as Releases são do mesmo repositório.
    #[test]
    fn a_pagina_do_projeto_e_a_das_releases() {
        assert_eq!(PROJECT_PAGE, format!("https://github.com/{REPO}"));
        assert!(host_allowed(PROJECT_PAGE, ALLOWED_HOSTS));
    }

    #[test]
    fn os_hosts_do_atualizador() {
        assert!(host_allowed("https://api.github.com/repos/x", ALLOWED_HOSTS));
        assert!(host_allowed("https://release-assets.githubusercontent.com/github-production-release-asset/1", ALLOWED_HOSTS));
        assert!(!host_allowed("https://www.pathofexile.com/", ALLOWED_HOSTS));
        assert!(!host_allowed("https://githubusercontent.com.evil.example/", ALLOWED_HOSTS));
    }

    #[test]
    fn toda_chave_de_erro_tem_nome() {
        for err in [UpdateError::NoAsset, UpdateError::Disk, UpdateError::NotSelfUpdating] {
            assert!(err.key().starts_with("update.err."));
        }
        assert_eq!(UpdateError::Net(NetError::new(NetErrorKind::Offline)).key(), "net.err.offline");
    }
}
