//! Os pacotes do Linux: `.deb`, `.rpm`, AppImage e `.tar.gz`, todos da mesma árvore instalada.
//!
//! O binário não tem dependência além da glibc: Wayland, xkbcommon, Vulkan/EGL e X11 são abertos em tempo de execução,
//! então os pacotes só declaram o que o desktop já tem. Detalhes em `empacotamento/linux/LEIA.md`.

use std::path::Path;
use std::process::Command;

use crate::{copy_dir, install, open_dirs, run, set_mode, size_kib, which, write, Context, Result, NAME};

pub const FORMATS: &[&str] = &["deb", "rpm", "appimage", "tar"];

const APPSTREAM_ID: &str = "io.github.nanow.GuiaDoExilado";
const ARCH: &str = "x86_64";
const ARCH_DEB: &str = "amd64";
/// A glibc que vale quando o `objdump` não responde.
const GLIBC_FALLBACK: &str = "2.35";
/// Os lados do ícone no tema `hicolor`: os PNG de `assets/icones/app/` (saem do `gde-importar icone-do-app`).
const ICON_SIDES: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];
/// O ícone do AppImage e do `.tar.gz`.
const ICON_256: &str = "assets/icones/app/256.png";

const SUMMARY: &str = "Path of Exile 2 companion (campaign, regex, maps, price check)";
const DESCRIPTION: &str = "Guia do Exilado: campaign route with timer, regex generator, waystone checks, guides, builds, economy and
price check, with overlays on top of the game, in Portuguese and English. No memory reading, no OCR and no
injection into the game.";

/// Gera os formatos pedidos. Devolve os nomes em `dist/` e a nota da glibc para o resumo.
pub fn packages(context: &Context) -> Result<(Vec<String>, String)> {
    let glibc = min_glibc(&context.binary).unwrap_or_else(|| GLIBC_FALLBACK.to_owned());
    let tree = context.work.join("raiz");
    install_tree(context, &tree)?;

    let mut made = Vec::new();
    if context.wants("deb") {
        match which("dpkg-deb") {
            Some(_) => made.push(deb(context, &tree, &glibc)?),
            None => eprintln!("pulando o .deb: dpkg-deb não está instalado"),
        }
    }
    if context.wants("rpm") {
        match which("rpmbuild") {
            Some(_) => made.push(rpm(context, &tree, &glibc)?),
            None => eprintln!("pulando o .rpm: rpmbuild não está instalado (no Ubuntu, o pacote 'rpm')"),
        }
    }
    if context.wants("appimage") {
        let tool = std::env::var_os("APPIMAGETOOL").map(std::path::PathBuf::from).or_else(|| which("appimagetool"));
        match tool.filter(|tool| tool.is_file()) {
            Some(tool) => made.push(appimage(context, &tree, &tool)?),
            None => eprintln!("pulando o AppImage: appimagetool não está no PATH (nem em APPIMAGETOOL)"),
        }
    }
    if context.wants("tar") {
        made.push(tarball(context)?);
    }
    Ok((made, format!(" · glibc >= {glibc}")))
}

/// A glibc mais nova que o binário exige. Símbolos fracos não contam: o std os testa antes de usar.
fn min_glibc(binary: &Path) -> Option<String> {
    let output = Command::new("objdump").arg("-T").arg(binary).output().ok()?;
    newest_glibc(&String::from_utf8_lossy(&output.stdout))
}

fn newest_glibc(table: &str) -> Option<String> {
    table
        .lines()
        .filter(|line| line.split_whitespace().nth(1) != Some("w"))
        .filter_map(|line| {
            let start = line.find("GLIBC_")? + "GLIBC_".len();
            let version: String = line[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let parts: Vec<u32> = version.split('.').map(str::parse).collect::<std::result::Result<_, _>>().ok()?;
            Some((parts, version))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, version)| version)
}

/// A árvore instalada, a mesma em todos os formatos.
fn install_tree(context: &Context, tree: &Path) -> Result<()> {
    let root = &context.root;
    let doc = tree.join(format!("usr/share/doc/{NAME}"));
    install(&context.binary, &tree.join(format!("usr/bin/{NAME}")), 0o755)?;
    install(
        &root.join(format!("empacotamento/linux/{NAME}.desktop")),
        &tree.join(format!("usr/share/applications/{NAME}.desktop")),
        0o644,
    )?;
    install(
        &root.join(format!("empacotamento/linux/{APPSTREAM_ID}.metainfo.xml")),
        &tree.join(format!("usr/share/metainfo/{APPSTREAM_ID}.metainfo.xml")),
        0o644,
    )?;
    // O ícone em cada lado e o vetor: o menu e o dock acham pelo `Icon=`.
    for side in ICON_SIDES {
        install(
            &root.join(format!("assets/icones/app/{side}.png")),
            &tree.join(format!("usr/share/icons/hicolor/{side}x{side}/apps/{NAME}.png")),
            0o644,
        )?;
    }
    install(&root.join("assets/icones/app/app.svg"), &tree.join(format!("usr/share/icons/hicolor/scalable/apps/{NAME}.svg")), 0o644)?;
    install(&root.join("LICENSE"), &doc.join("LICENSE"), 0o644)?;
    install(&root.join("NOTICE.md"), &doc.join("NOTICE.md"), 0o644)?;
    install(&root.join("empacotamento/linux/LEIA.md"), &doc.join("LEIA.md"), 0o644)?;
    // O script que registra os atalhos no COSMIC (modo sem leitura de teclado): vai junto, fora do PATH.
    install(&root.join("scripts/atalhos-cosmic.py"), &tree.join(format!("usr/share/{NAME}/atalhos-cosmic.py")), 0o755)?;
    open_dirs(tree)
}

fn deb(context: &Context, tree: &Path, glibc: &str) -> Result<String> {
    let version = &context.version;
    let deb = context.work.join("deb");
    copy_dir(tree, &deb)?;
    // Debian quer o aviso de licença em copyright, no formato de máquina.
    write(
        &deb.join(format!("usr/share/doc/{NAME}/copyright")),
        format!(
            "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Guia do Exilado
Upstream-Contact: Nanow

Files: *
Copyright: 2026 Guia do Exilado contributors
License: MIT
 Ver /usr/share/doc/{NAME}/LICENSE. Avisos de terceiros (Exile-UI, Exiled Exchange 2, fontes SIL OFL 1.1,
 marcas da Grinding Gear Games) em /usr/share/doc/{NAME}/NOTICE.md.
"
        )
        .as_bytes(),
    )?;
    set_mode(&deb.join(format!("usr/share/doc/{NAME}/copyright")), 0o644)?;
    let installed = size_kib(&deb.join("usr"));
    // Depends: só o que nenhum desktop Linux deixa de ter. O resto é aberto em tempo de execução e tem reserva (sem
    // Vulkan nem EGL o iced desenha por software), então vai em Recommends.
    let description = DESCRIPTION.lines().map(|line| format!(" {line}")).collect::<Vec<_>>().join("\n");
    let control = deb.join("DEBIAN/control");
    write(
        &control,
        format!(
            "Package: {NAME}
Version: {version}
Section: games
Priority: optional
Architecture: {ARCH_DEB}
Maintainer: Guia do Exilado <noreply@guia-do-exilado.invalid>
Installed-Size: {installed}
Depends: libc6 (>= {glibc}), libwayland-client0, libxkbcommon0
Recommends: libvulkan1, libegl1, libwayland-egl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0
Suggests: python3
Description: {SUMMARY}
{description}
"
        )
        .as_bytes(),
    )?;
    set_mode(&control, 0o644)?;
    open_dirs(&deb)?;
    let name = format!("{NAME}_{version}_{ARCH_DEB}.deb");
    run(Command::new("dpkg-deb").arg("--root-owner-group").arg("--build").arg(&deb).arg(context.dist.join(&name)).stdout(std::process::Stdio::null()))?;
    Ok(name)
}

fn rpm(context: &Context, tree: &Path, glibc: &str) -> Result<String> {
    let version = &context.version;
    let rpm = context.work.join("rpm");
    for dir in ["BUILD", "RPMS", "SOURCES", "SPECS", "SRPMS"] {
        std::fs::create_dir_all(rpm.join(dir)).map_err(|err| format!("não criei {dir}: {err}"))?;
    }
    let spec = rpm.join(format!("SPECS/{NAME}.spec"));
    let tree = tree.display();
    write(
        &spec,
        format!(
            "# O binário já vem pronto (cargo build --release): o rpmbuild só arruma os arquivos.
%global debug_package %{{nil}}
%global __strip /bin/true
%define _build_id_links none

Name:           {NAME}
Version:        {version}
Release:        1
Summary:        {SUMMARY}
License:        MIT
BuildArch:      {ARCH}
Requires:       glibc >= {glibc}
Requires:       libwayland-client
Requires:       libxkbcommon
Recommends:     vulkan-loader
Recommends:     mesa-libEGL
Recommends:     libwayland-egl
Recommends:     libX11
Recommends:     libX11-xcb
Recommends:     libXcursor
Recommends:     libXi
Recommends:     libxkbcommon-x11

%description
{DESCRIPTION}

%install
mkdir -p %{{buildroot}}
cp -a {tree}/. %{{buildroot}}/

%files
%license /usr/share/doc/{NAME}/LICENSE
%doc /usr/share/doc/{NAME}/NOTICE.md
%doc /usr/share/doc/{NAME}/LEIA.md
/usr/bin/{NAME}
/usr/share/applications/{NAME}.desktop
/usr/share/metainfo/{APPSTREAM_ID}.metainfo.xml
/usr/share/icons/hicolor/*/apps/{NAME}.*
/usr/share/{NAME}/
"
        )
        .as_bytes(),
    )?;
    run(Command::new("rpmbuild")
        .args(["-bb", "--quiet", "--define"])
        .arg(format!("_topdir {}", rpm.display()))
        .arg(&spec)
        .stdout(std::process::Stdio::null()))?;
    let name = format!("{NAME}-{version}-1.{ARCH}.rpm");
    std::fs::copy(rpm.join(format!("RPMS/{ARCH}/{name}")), context.dist.join(&name)).map_err(|err| format!("não copiei o .rpm: {err}"))?;
    Ok(name)
}

fn appimage(context: &Context, tree: &Path, tool: &Path) -> Result<String> {
    let root = &context.root;
    let appdir = context.work.join("GuiaDoExilado.AppDir");
    copy_dir(tree, &appdir)?;
    install(&root.join("empacotamento/linux/AppRun"), &appdir.join("AppRun"), 0o755)?;
    install(&root.join(format!("empacotamento/linux/{NAME}.desktop")), &appdir.join(format!("{NAME}.desktop")), 0o644)?;
    install(&root.join(ICON_256), &appdir.join(format!("{NAME}.png")), 0o644)?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(format!("{NAME}.png"), appdir.join(".DirIcon")).map_err(|err| format!("não criei o .DirIcon: {err}"))?;
    let name = format!("Guia_do_Exilado-{}-{ARCH}.AppImage", context.version);
    let out = context.dist.join(&name);
    // Sem FUSE (CI, contêiner) o appimagetool roda extraído.
    run(Command::new(tool)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .env("ARCH", ARCH)
        .env("VERSION", &context.version)
        .arg("--no-appstream")
        .arg(&appdir)
        .arg(&out)
        .stdout(std::process::Stdio::null()))?;
    set_mode(&out, 0o755)?;
    Ok(name)
}

/// O portátil sem instalador: o binário e o que ajuda a pô-lo no menu.
fn tarball(context: &Context) -> Result<String> {
    let root = &context.root;
    let folder_name = format!("{NAME}-{}", context.version);
    let folder = context.work.join(&folder_name);
    install(&context.binary, &folder.join(NAME), 0o755)?;
    for file in [format!("empacotamento/linux/{NAME}.desktop"), "LICENSE".into(), "NOTICE.md".into(), "empacotamento/linux/LEIA.md".into()] {
        let source = root.join(&file);
        let name = source.file_name().ok_or("arquivo sem nome")?.to_owned();
        install(&source, &folder.join(name), 0o644)?;
    }
    install(&root.join(ICON_256), &folder.join(format!("{NAME}.png")), 0o644)?;
    install(&root.join("scripts/atalhos-cosmic.py"), &folder.join("atalhos-cosmic.py"), 0o755)?;
    open_dirs(&folder)?;
    let name = format!("{NAME}-{}-linux-{ARCH}.tar.gz", context.version);
    run(Command::new("tar")
        .arg("-C")
        .arg(&context.work)
        .args(["--owner=0", "--group=0", "-czf"])
        .arg(context.dist.join(&name))
        .arg(&folder_name))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trecho do `objdump -T` de verdade: o fraco (`w`) não conta, e a versão é comparada como número.
    #[test]
    fn a_glibc_mais_nova_que_o_binario_pede() {
        let tabela = "\
0000000000000000      DF *UND*\t0000000000000000 (GLIBC_2.2.5) free
0000000000000000      DF *UND*\t0000000000000000 (GLIBC_2.34) pthread_create
0000000000000000  w   DF *UND*\t0000000000000000 (GLIBC_2.39) __cxa_thread_atexit_impl
0000000000000000      DF *UND*\t0000000000000000 (GLIBC_2.9) pipe2
0000000000000000  w   D  *UND*\t0000000000000000  __gmon_start__
";
        assert_eq!(newest_glibc(tabela).as_deref(), Some("2.34"), "2.34 > 2.9, e o 2.39 é fraco");
        assert_eq!(newest_glibc(""), None);
    }

    /// A árvore e o `.tar.gz` saem com o binário, o ícone de cada lado e as permissões certas, sem as ferramentas de
    /// pacote do sistema.
    #[cfg(unix)]
    #[test]
    fn a_arvore_instalada_tem_tudo() {
        use std::os::unix::fs::PermissionsExt;
        let work = std::env::temp_dir().join(format!("gde-xtask-arvore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        let binary = work.join("bin");
        write(&binary, b"binario").unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let context = Context {
            root,
            version: "9.9.9".into(),
            binary,
            dist: work.join("dist"),
            work: work.join("trabalho"),
            formats: vec!["tar".into()],
        };
        let tree = context.work.join("raiz");
        install_tree(&context, &tree).unwrap();
        let mode = |file: &str| std::fs::metadata(tree.join(file)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&format!("usr/bin/{NAME}")), 0o755);
        assert_eq!(mode(&format!("usr/share/applications/{NAME}.desktop")), 0o644);
        assert_eq!(mode("usr/share"), 0o755);
        for side in ICON_SIDES {
            assert!(tree.join(format!("usr/share/icons/hicolor/{side}x{side}/apps/{NAME}.png")).is_file(), "{side}");
        }
        assert!(tree.join(format!("usr/share/icons/hicolor/scalable/apps/{NAME}.svg")).is_file());
        std::fs::create_dir_all(&context.dist).unwrap();
        if which("tar").is_some() {
            let name = tarball(&context).unwrap();
            assert_eq!(name, format!("{NAME}-9.9.9-linux-{ARCH}.tar.gz"));
            assert!(context.dist.join(&name).is_file());
        }
        drop(context);
        let _ = std::fs::remove_dir_all(&work);
    }
}
