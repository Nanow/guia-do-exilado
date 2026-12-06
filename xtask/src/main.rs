//! As tarefas do repositório, em Rust e sem bash: `cargo xtask <tarefa>` (o atalho está em `.cargo/config.toml`).
//!
//! Hoje há uma tarefa, `pacotes`, que gera os pacotes do Guia em `dist/`, com o `SHA256SUMS`: no Linux, o `.deb`, o
//! `.rpm`, o AppImage e o `.tar.gz` ([`linux`]); no Windows, o `.exe` portátil e o instalador ([`windows`]). Ela
//! substitui o `scripts/empacotar-linux.sh` (proposta 7 da revisão para o Windows, `docs/ARQUITETURA.md`), e roda igual
//! no Linux e no Windows. Os do Windows também saem daqui do Linux, compilados para o `x86_64-pc-windows-gnu`.
//!
//! As ferramentas de cada formato continuam sendo as do sistema (`dpkg-deb`, `rpmbuild`, `appimagetool`, `tar`,
//! `makensis`): a que falta faz o formato ser pulado com aviso, e nunca é baixada daqui. Quem baixa o `appimagetool` é a
//! CI. Os nomes dos arquivos são os que o atualizador procura na Release (`gde-net/src/updater.rs`).

mod linux;
mod windows;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use sha2::{Digest, Sha256};

/// O nome do executável e dos pacotes do sistema.
pub const NAME: &str = "guia-do-exilado";

pub type Result<T> = std::result::Result<T, String>;

const HELP: &str = "\
cargo xtask pacotes                          compila em release e gera os pacotes deste sistema em dist/
cargo xtask pacotes --sistema windows        os do Windows (do Linux, compilando para x86_64-pc-windows-gnu)
cargo xtask pacotes --sem-compilar           usa o binário de release que já existe
cargo xtask pacotes --formatos deb,tar       só alguns formatos

Formatos do Linux: deb, rpm, appimage, tar. Do Windows: portatil, instalador.
O formato cuja ferramenta falta (dpkg-deb, rpmbuild, appimagetool, makensis) é pulado com aviso.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("pacotes") => match Options::parse(&args[1..]).and_then(|options| packages(&options)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xtask: {err}");
                ExitCode::FAILURE
            }
        },
        None | Some("-h" | "--help" | "ajuda") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("tarefa desconhecida: {other}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

/// Para qual sistema são os pacotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Linux,
    Windows,
}

impl System {
    /// O sistema desta máquina.
    const fn host() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    const fn formats(self) -> &'static [&'static str] {
        match self {
            Self::Linux => linux::FORMATS,
            Self::Windows => windows::FORMATS,
        }
    }

    /// O alvo do `cargo build`, quando ele não é o desta máquina.
    fn cross_target(self) -> Result<Option<&'static str>> {
        match (self, System::host()) {
            (Self::Windows, Self::Linux) => Ok(Some("x86_64-pc-windows-gnu")),
            (Self::Linux, Self::Windows) => Err("os pacotes do Linux só se geram no Linux".into()),
            _ => Ok(None),
        }
    }

    const fn exe(self) -> &'static str {
        match self {
            Self::Linux => NAME,
            Self::Windows => "guia-do-exilado.exe",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    system: System,
    build: bool,
    formats: Vec<String>,
}

impl Options {
    fn parse(args: &[String]) -> Result<Self> {
        let mut system = System::host();
        let mut build = true;
        let mut formats: Option<String> = None;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().cloned().ok_or_else(|| format!("{name} pede um valor"));
            match arg.as_str() {
                "--sem-compilar" => build = false,
                "--sistema" => system = parse_system(&value("--sistema")?)?,
                "--formatos" => formats = Some(value("--formatos")?),
                other => {
                    if let Some(name) = other.strip_prefix("--sistema=") {
                        system = parse_system(name)?;
                    } else if let Some(list) = other.strip_prefix("--formatos=") {
                        formats = Some(list.to_owned());
                    } else {
                        return Err(format!("argumento desconhecido: {other}"));
                    }
                }
            }
        }
        let formats: Vec<String> = match formats {
            Some(list) => list.split(',').map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect(),
            None => system.formats().iter().map(|name| (*name).to_owned()).collect(),
        };
        if let Some(unknown) = formats.iter().find(|name| !system.formats().contains(&name.as_str())) {
            return Err(format!("formato desconhecido para {system:?}: {unknown} (há {})", system.formats().join(", ")));
        }
        Ok(Self { system, build, formats })
    }
}

fn parse_system(name: &str) -> Result<System> {
    match name {
        "linux" => Ok(System::Linux),
        "windows" => Ok(System::Windows),
        other => Err(format!("sistema desconhecido: {other} (linux ou windows)")),
    }
}

/// O que cada formato usa: a versão, o binário de release, a pasta de saída e uma de trabalho, apagada no fim.
pub struct Context {
    pub root: PathBuf,
    pub version: String,
    pub binary: PathBuf,
    pub dist: PathBuf,
    pub work: PathBuf,
    formats: Vec<String>,
}

impl Context {
    /// Este formato foi pedido?
    pub fn wants(&self, format: &str) -> bool {
        self.formats.iter().any(|name| name == format)
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.work);
    }
}

fn packages(options: &Options) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("o xtask fica numa pasta da raiz")?.to_path_buf();
    let version = workspace_version(&read(&root.join("Cargo.toml"))?)?;
    let target = options.system.cross_target()?;
    if options.build {
        build(&root, target)?;
    }
    let target_dir = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let binary = target.map_or(target_dir.clone(), |triple| target_dir.join(triple)).join("release").join(options.system.exe());
    if !binary.is_file() {
        return Err(format!("binário de release não encontrado: {}", binary.display()));
    }
    check_personal_paths(&binary)?;

    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).map_err(|err| format!("não criei {}: {err}", dist.display()))?;
    let work = std::env::temp_dir().join(format!("gde-pacotes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|err| format!("não criei {}: {err}", work.display()))?;
    let context = Context { root, version, binary, dist, work, formats: options.formats.clone() };

    let (made, note) = match options.system {
        System::Linux => linux::packages(&context)?,
        System::Windows => (windows::packages(&context)?, String::new()),
    };
    if made.is_empty() {
        return Err("nenhum pacote gerado".into());
    }
    // A mesma conferência que o atualizador faz: o SHA-256 de cada arquivo. As linhas de antes ficam, enquanto o
    // arquivo delas existir: os pacotes do Linux e os do Windows dividem o mesmo `dist/`.
    let sums_file = context.dist.join("SHA256SUMS");
    let mut fresh = Vec::new();
    for name in &made {
        fresh.push((sha256(&context.dist.join(name))?, name.clone()));
    }
    let before = std::fs::read_to_string(&sums_file).unwrap_or_default();
    let sums = merge_sums(&before, &fresh, |name| context.dist.join(name).is_file());
    write(&sums_file, sums.as_bytes())?;
    println!("versão {}{note}", context.version);
    for name in &made {
        let size = std::fs::metadata(context.dist.join(name)).map_or(0, |meta| meta.len());
        println!("  dist/{name} ({:.1} MB)", size as f64 / 1_048_576.0);
    }
    Ok(())
}

/// O `SHA256SUMS` novo: as linhas de agora e, das de antes, as dos arquivos que não foram refeitos e ainda existem.
fn merge_sums(before: &str, fresh: &[(String, String)], exists: impl Fn(&str) -> bool) -> String {
    let mut lines: Vec<(String, String)> = before
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, name)| !fresh.iter().any(|(_, made)| made == name) && exists(name))
        .map(|(hash, name)| (hash.to_owned(), name.to_owned()))
        .collect();
    lines.extend(fresh.iter().cloned());
    lines.sort_by(|a, b| a.1.cmp(&b.1));
    lines.iter().fold(String::new(), |mut out, (hash, name)| {
        let _ = writeln!(out, "{hash}  {name}");
        out
    })
}

/// A versão do workspace (`[workspace.package]` do `Cargo.toml`): a que o app mostra e o atualizador compara.
fn workspace_version(manifest: &str) -> Result<String> {
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[workspace.package]";
        } else if inside {
            if let Some(value) = line.strip_prefix("version = \"").and_then(|rest| rest.strip_suffix('"')) {
                return Ok(value.to_owned());
            }
        }
    }
    Err("não achei a versão do [workspace.package] no Cargo.toml".into())
}

/// Compila em release. As mensagens de pânico das bibliotecas levam o caminho do código-fonte, e o do registro do
/// cargo fica dentro da pasta pessoal: cada prefixo vira um neutro (o `trim-paths` do cargo faria isso sozinho, mas
/// ainda não é estável). Vai pelo `CARGO_ENCODED_RUSTFLAGS`, que aceita caminho com espaço, e que passa por cima dos
/// `rustflags` do `.cargo/config.toml`: os de lá que valem para o pacote são repetidos aqui ([`STATIC_CRT`]).
fn build(root: &Path, target: Option<&str>) -> Result<()> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(cargo);
    command.current_dir(root).args(["build", "--release", "--locked", "-p", NAME]);
    if let Some(triple) = target {
        command.args(["--target", triple]);
    }
    command.env("CARGO_ENCODED_RUSTFLAGS", rustflags(root, target)).env_remove("RUSTFLAGS");
    run(&mut command)
}

/// O C runtime dentro do `.exe`, o mesmo do `.cargo/config.toml` para o Windows com MSVC (o porquê está lá).
const STATIC_CRT: [&str; 2] = ["-C", "target-feature=+crt-static"];

fn rustflags(root: &Path, target: Option<&str>) -> String {
    let mut flags: Vec<String> = std::env::var("RUSTFLAGS").unwrap_or_default().split_whitespace().map(str::to_owned).collect();
    if target.is_none() && cfg!(all(windows, target_env = "msvc")) {
        flags.extend(STATIC_CRT.map(str::to_owned));
    }
    let home = home();
    let cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|home| home.join(".cargo")));
    let rustup_home = std::env::var_os("RUSTUP_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|home| home.join(".rustup")));
    let mut remap = |from: PathBuf, to: &str| flags.push(format!("--remap-path-prefix={}={to}", from.display()));
    if let Some(cargo_home) = cargo_home {
        remap(cargo_home.join("registry").join("src"), "/cargo/registry/src");
        remap(cargo_home.join("git").join("checkouts"), "/cargo/git");
    }
    if let Some(rustup_home) = rustup_home {
        remap(rustup_home, "/rustup");
    }
    remap(root.to_path_buf(), "/guia-do-exilado");
    flags.join("\u{1f}")
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|home| home.as_os_str().len() > 1)
}

/// A porta da regra do projeto: binário com a pasta pessoal de quem compilou não vira pacote.
fn check_personal_paths(binary: &Path) -> Result<()> {
    let Some(home) = home() else { return Ok(()) };
    let mut needle = home.into_os_string();
    needle.push(std::path::MAIN_SEPARATOR_STR);
    let needle = needle.to_string_lossy().into_owned();
    let bytes = std::fs::read(binary).map_err(|err| format!("não li {}: {err}", binary.display()))?;
    let found = count(&bytes, needle.as_bytes());
    if found > 0 {
        return Err(format!(
            "o binário tem caminhos de {needle} dentro ({found} ocorrências): gere sem --sem-compilar, para os caminhos serem trocados"
        ));
    }
    Ok(())
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.windows(needle.len()).filter(|window| *window == needle).count()
}

fn sha256(file: &Path) -> Result<String> {
    let mut reader = std::fs::File::open(file).map_err(|err| format!("não abri {}: {err}", file.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|err| format!("não li {}: {err}", file.display()))?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash.finalize().iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    }))
}

// ───────────────────────── o que os formatos dividem ─────────────────────────

/// Roda um programa, e o erro diz qual foi.
pub fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(|err| format!("não rodou o {program}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("o {program} terminou com {status}"))
    }
}

/// O programa no `PATH`, se existir.
pub fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let names = [program.to_owned(), format!("{program}.exe")];
        names.into_iter().map(|name| dir.join(name)).find(|file| file.is_file())
    })
}

pub fn read(file: &Path) -> Result<String> {
    std::fs::read_to_string(file).map_err(|err| format!("não li {}: {err}", file.display()))
}

pub fn write(file: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("não criei {}: {err}", dir.display()))?;
    }
    std::fs::write(file, bytes).map_err(|err| format!("não gravei {}: {err}", file.display()))
}

/// Copia um arquivo para `dest`, criando as pastas, com as permissões `mode` (no Unix).
pub fn install(source: &Path, dest: &Path, mode: u32) -> Result<()> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("não criei {}: {err}", dir.display()))?;
    }
    std::fs::copy(source, dest).map_err(|err| format!("não copiei {} para {}: {err}", source.display(), dest.display()))?;
    set_mode(dest, mode)
}

/// As permissões de um arquivo, no Unix. Explícitas, e não as da máscara de quem roda: o pacote sai igual em qualquer
/// máquina.
pub fn set_mode(file: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode))
            .map_err(|err| format!("não mudei as permissões de {}: {err}", file.display()))?;
    }
    #[cfg(not(unix))]
    let _ = (file, mode);
    Ok(())
}

/// Copia uma pasta inteira, com as permissões dos arquivos.
pub fn copy_dir(source: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).map_err(|err| format!("não criei {}: {err}", dest.display()))?;
    let entries = std::fs::read_dir(source).map_err(|err| format!("não li {}: {err}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("não li {}: {err}", source.display()))?;
        let to = dest.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), &to).map_err(|err| format!("não copiei {}: {err}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// Todas as pastas abaixo de `dir` (e ela) com 0755.
pub fn open_dirs(dir: &Path) -> Result<()> {
    set_mode(dir, 0o755)?;
    let entries = std::fs::read_dir(dir).map_err(|err| format!("não li {}: {err}", dir.display()))?;
    for entry in entries.flatten() {
        if entry.path().is_dir() && !entry.path().is_symlink() {
            open_dirs(&entry.path())?;
        }
    }
    Ok(())
}

/// O tamanho de tudo o que está abaixo de `dir`, em KiB, arredondado para cima por arquivo (como o `du`).
pub fn size_kib(dir: &Path) -> u64 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().fold(0, |total, entry| {
        let path = entry.path();
        if path.is_dir() {
            total + size_kib(&path)
        } else {
            total + std::fs::metadata(&path).map_or(0, |meta| meta.len().div_ceil(1024))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<Options> {
        Options::parse(&args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn os_argumentos() {
        let padrao = options(&[]).unwrap();
        assert!(padrao.build);
        assert_eq!(padrao.system, System::host());
        assert_eq!(padrao.formats, System::host().formats());
        let windows = options(&["--sistema", "windows", "--sem-compilar", "--formatos=portatil"]).unwrap();
        assert_eq!(windows, Options { system: System::Windows, build: false, formats: vec!["portatil".into()] });
        let linux = options(&["--sistema=linux", "--formatos", "deb, tar"]).unwrap();
        assert_eq!(linux.formats, ["deb", "tar"]);
        assert!(options(&["--sistema", "linux", "--formatos", "portatil"]).is_err(), "formato do outro sistema");
        assert!(options(&["--sistema", "mac"]).is_err());
        assert!(options(&["--formatos"]).is_err(), "sem valor");
        assert!(options(&["--qualquer"]).is_err());
    }

    #[test]
    fn a_versao_e_a_do_workspace() {
        let manifest = "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"0.7.0\"\nedition = \"2021\"\n";
        assert_eq!(workspace_version(manifest).unwrap(), "0.7.0");
        assert!(workspace_version("[package]\nversion = \"1.0.0\"\n").is_err());
        let real = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml")).unwrap();
        assert_eq!(workspace_version(&real).unwrap(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn os_caminhos_pessoais_viram_neutros() {
        let flags = rustflags(Path::new("/raiz"), None);
        let flags: Vec<&str> = flags.split('\u{1f}').collect();
        assert!(flags.contains(&"--remap-path-prefix=/raiz=/guia-do-exilado"), "{flags:?}");
        assert!(flags.iter().any(|flag| flag.ends_with("=/cargo/registry/src")), "{flags:?}");
        // O `CARGO_ENCODED_RUSTFLAGS` apaga os do `.cargo/config.toml`: o C runtime estático do MSVC tem de vir daqui.
        assert_eq!(flags.contains(&STATIC_CRT[1]), cfg!(all(windows, target_env = "msvc")), "{flags:?}");
        let cruzado = rustflags(Path::new("/raiz"), Some("x86_64-pc-windows-gnu"));
        assert!(!cruzado.contains(STATIC_CRT[1]), "o alvo do Linux para o Windows segue o padrão dele");
    }

    #[test]
    fn o_sha256sums_junta_os_dois_sistemas() {
        let antes = "aaa  pacote.deb\nbbb  velho.exe\nccc  sumiu.rpm\n";
        let novo = [("ddd".to_owned(), "velho.exe".to_owned()), ("eee".to_owned(), "novo.exe".to_owned())];
        let junto = merge_sums(antes, &novo, |name| name != "sumiu.rpm");
        assert_eq!(junto, "eee  novo.exe\naaa  pacote.deb\nddd  velho.exe\n");
        assert_eq!(merge_sums("", &novo, |_| true), "eee  novo.exe\nddd  velho.exe\n");
    }

    #[test]
    fn conta_as_ocorrencias() {
        assert_eq!(count(b"a/home/x/b/home/x/", b"/home/x/"), 2);
        assert_eq!(count(b"nada", b"/home/x/"), 0);
        assert_eq!(count(b"x", b""), 0);
    }

    #[test]
    fn o_alvo_do_windows_daqui() {
        if System::host() == System::Linux {
            assert_eq!(System::Windows.cross_target().unwrap(), Some("x86_64-pc-windows-gnu"));
            assert_eq!(System::Linux.cross_target().unwrap(), None);
        } else {
            assert!(System::Linux.cross_target().is_err());
        }
    }
}
