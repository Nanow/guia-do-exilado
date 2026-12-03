#!/usr/bin/env bash
# Empacota o Guia do Exilado para Linux (Fase 7): .deb, .rpm, AppImage e .tar.gz, todos em dist/, com SHA256SUMS.
#
#   scripts/empacotar-linux.sh                     # compila em release e gera o que der nesta máquina
#   scripts/empacotar-linux.sh --sem-compilar      # usa o binário de release que já existe
#   scripts/empacotar-linux.sh --formatos deb,tar  # só alguns formatos
#
# O que cada formato precisa: .deb → dpkg-deb (Debian, Ubuntu, Pop!_OS); .rpm → rpmbuild (pacote `rpm` no Ubuntu,
# `rpm-build` no Fedora); AppImage → appimagetool no PATH (ou na variável APPIMAGETOOL); .tar.gz → tar. O formato cuja
# ferramenta falta é pulado com aviso, nunca baixado daqui: quem baixa o appimagetool é a CI.
#
# O binário não tem dependência além da glibc (>= 2.35): Wayland, xkbcommon, Vulkan/EGL e X11 são abertos em tempo de
# execução, então os pacotes só declaram o que o desktop já tem. Detalhes em empacotamento/linux/LEIA.md.
set -euo pipefail
umask 022

cd "$(dirname "$0")/.."
RAIZ="$PWD"
NOME="guia-do-exilado"
ID_APPSTREAM="io.github.nanow.GuiaDoExilado"
ARQ="x86_64"
ARQ_DEB="amd64"

compilar=1
formatos="deb,rpm,appimage,tar"
while [ $# -gt 0 ]; do
    case "$1" in
        --sem-compilar) compilar=0 ;;
        --formatos) formatos="$2"; shift ;;
        --formatos=*) formatos="${1#--formatos=}" ;;
        -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
        *) echo "argumento desconhecido: $1" >&2; exit 2 ;;
    esac
    shift
done
quer() { case ",$formatos," in *",$1,"*) return 0 ;; *) return 1 ;; esac; }

# A versão é a do workspace (Cargo.toml), a mesma que o app mostra e que o atualizador compara.
VERSAO="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml | head -n1)"
[ -n "$VERSAO" ] || { echo "não achei a versão em Cargo.toml" >&2; exit 1; }

ALVO="${CARGO_TARGET_DIR:-$RAIZ/target}"
BINARIO="$ALVO/release/$NOME"
if [ "$compilar" = 1 ]; then
    # As mensagens de pânico das bibliotecas levam o caminho do código-fonte, e o do registro do cargo fica dentro da
    # pasta pessoal (`/home/<usuário>/.cargo/...`). Caminho pessoal não entra no binário (regra do projeto): troca
    # cada prefixo por um neutro. O `trim-paths` do cargo faria isso sozinho, mas ainda não é estável (1.100).
    casa_cargo="${CARGO_HOME:-$HOME/.cargo}"
    casa_rustup="${RUSTUP_HOME:-$HOME/.rustup}"
    export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$casa_cargo/registry/src=/cargo/registry/src --remap-path-prefix=$casa_cargo/git/checkouts=/cargo/git --remap-path-prefix=$casa_rustup=/rustup --remap-path-prefix=$RAIZ=/guia-do-exilado"
    cargo build --release --locked -p "$NOME"
fi
[ -x "$BINARIO" ] || { echo "binário de release não encontrado: $BINARIO" >&2; exit 1; }

# A porta da regra: binário com a pasta pessoal de quem compilou não vira pacote.
if [ -n "${HOME:-}" ] && [ "$HOME" != "/" ] && grep -qaF "$HOME/" "$BINARIO"; then
    echo "o binário tem caminhos de $HOME dentro ($(grep -caF "$HOME/" "$BINARIO") ocorrências): compile por este script," >&2
    echo "sem --sem-compilar, para os caminhos serem trocados" >&2
    exit 1
fi

# A glibc mais nova que o binário exige (símbolos fracos não contam: o std os testa antes de usar).
glibc_minima() {
    objdump -T "$1" 2>/dev/null | awk '$2 != "w" && /GLIBC_[0-9]/ { match($0, /GLIBC_[0-9.]+/); print substr($0, RSTART + 6, RLENGTH - 6) }' \
        | sort -uV | tail -n1
}
GLIBC="$(glibc_minima "$BINARIO" || true)"
GLIBC="${GLIBC:-2.35}"

DIST="$RAIZ/dist"
TRABALHO="$(mktemp -d)"
trap 'rm -rf "$TRABALHO"' EXIT
mkdir -p "$DIST"

# ───────────── a árvore instalada, a mesma em todos os formatos ─────────────
ARVORE="$TRABALHO/raiz"
LADOS_DO_ICONE="16 22 24 32 48 64 128 256 512"
instalar_arvore() {
    local destino="$1"
    install -Dm755 "$BINARIO" "$destino/usr/bin/$NOME"
    install -Dm644 empacotamento/linux/$NOME.desktop "$destino/usr/share/applications/$NOME.desktop"
    install -Dm644 empacotamento/linux/$ID_APPSTREAM.metainfo.xml "$destino/usr/share/metainfo/$ID_APPSTREAM.metainfo.xml"
    # O ícone em cada lado (os PNG saem do `gde-importar icone-do-app`) e o vetor: o menu e o dock acham pelo `Icon=`.
    for lado in $LADOS_DO_ICONE; do
        install -Dm644 "assets/icones/app/$lado.png" "$destino/usr/share/icons/hicolor/${lado}x${lado}/apps/$NOME.png"
    done
    install -Dm644 assets/icones/app/app.svg "$destino/usr/share/icons/hicolor/scalable/apps/$NOME.svg"
    install -Dm644 LICENSE "$destino/usr/share/doc/$NOME/LICENSE"
    install -Dm644 NOTICE.md "$destino/usr/share/doc/$NOME/NOTICE.md"
    install -Dm644 empacotamento/linux/LEIA.md "$destino/usr/share/doc/$NOME/LEIA.md"
    # O script que registra os atalhos no COSMIC (modo sem leitura de teclado): vai junto, fora do PATH.
    install -Dm755 scripts/atalhos-cosmic.py "$destino/usr/share/$NOME/atalhos-cosmic.py"
}
instalar_arvore "$ARVORE"

gerados=()

# ───────────── .deb ─────────────
if quer deb; then
    if command -v dpkg-deb >/dev/null; then
        DEB="$TRABALHO/deb"
        cp -a "$ARVORE" "$DEB"
        mkdir -p "$DEB/DEBIAN"
        tamanho="$(du -sk "$DEB/usr" | cut -f1)"
        # Debian quer o aviso de licença em copyright, no formato de máquina.
        cat > "$DEB/usr/share/doc/$NOME/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Guia do Exilado
Upstream-Contact: Nanow

Files: *
Copyright: 2026 Guia do Exilado contributors
License: MIT
 Ver /usr/share/doc/$NOME/LICENSE. Avisos de terceiros (Exile-UI, Exiled Exchange 2, fontes SIL OFL 1.1,
 marcas da Grinding Gear Games) em /usr/share/doc/$NOME/NOTICE.md.
EOF
        # Depends: só o que nenhum desktop Linux deixa de ter. O resto é aberto em tempo de execução e tem reserva
        # (sem Vulkan nem EGL o iced desenha por software), então vai em Recommends.
        cat > "$DEB/DEBIAN/control" <<EOF
Package: $NOME
Version: $VERSAO
Section: games
Priority: optional
Architecture: $ARQ_DEB
Maintainer: Guia do Exilado <noreply@guia-do-exilado.invalid>
Installed-Size: $tamanho
Depends: libc6 (>= $GLIBC), libwayland-client0, libxkbcommon0
Recommends: libvulkan1, libegl1, libwayland-egl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0
Suggests: python3
Description: Path of Exile 2 companion (campaign, regex, maps, price check)
 Guia do Exilado: campaign route with timer, regex generator, waystone checks, guides, builds, economy and
 price check, with overlays on top of the game, in Portuguese and English. No memory reading, no OCR and no
 injection into the game.
EOF
        nome_deb="${NOME}_${VERSAO}_${ARQ_DEB}.deb"
        dpkg-deb --root-owner-group --build "$DEB" "$DIST/$nome_deb" >/dev/null
        gerados+=("$nome_deb")
    else
        echo "pulando o .deb: dpkg-deb não está instalado" >&2
    fi
fi

# ───────────── .rpm ─────────────
if quer rpm; then
    if command -v rpmbuild >/dev/null; then
        RPM="$TRABALHO/rpm"
        mkdir -p "$RPM"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
        cat > "$RPM/SPECS/$NOME.spec" <<EOF
# O binário já vem pronto (cargo build --release): o rpmbuild só arruma os arquivos.
%global debug_package %{nil}
%global __strip /bin/true
%define _build_id_links none

Name:           $NOME
Version:        $VERSAO
Release:        1
Summary:        Path of Exile 2 companion (campaign, regex, maps, price check)
License:        MIT
BuildArch:      $ARQ
Requires:       glibc >= $GLIBC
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
Guia do Exilado: campaign route with timer, regex generator, waystone checks, guides, builds, economy and
price check, with overlays on top of the game, in Portuguese and English. No memory reading, no OCR and no
injection into the game.

%install
mkdir -p %{buildroot}
cp -a $ARVORE/. %{buildroot}/

%files
%license /usr/share/doc/$NOME/LICENSE
%doc /usr/share/doc/$NOME/NOTICE.md
%doc /usr/share/doc/$NOME/LEIA.md
/usr/bin/$NOME
/usr/share/applications/$NOME.desktop
/usr/share/metainfo/$ID_APPSTREAM.metainfo.xml
/usr/share/icons/hicolor/*/apps/$NOME.*
/usr/share/$NOME/
EOF
        rpmbuild -bb --quiet --define "_topdir $RPM" "$RPM/SPECS/$NOME.spec" >/dev/null
        nome_rpm="${NOME}-${VERSAO}-1.${ARQ}.rpm"
        cp "$RPM/RPMS/$ARQ/$nome_rpm" "$DIST/$nome_rpm"
        gerados+=("$nome_rpm")
    else
        echo "pulando o .rpm: rpmbuild não está instalado (no Ubuntu, o pacote 'rpm')" >&2
    fi
fi

# ───────────── AppImage ─────────────
if quer appimage; then
    ferramenta="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
    if [ -n "$ferramenta" ] && [ -x "$ferramenta" ]; then
        APPDIR="$TRABALHO/GuiaDoExilado.AppDir"
        cp -a "$ARVORE" "$APPDIR"
        install -Dm755 empacotamento/linux/AppRun "$APPDIR/AppRun"
        cp empacotamento/linux/$NOME.desktop "$APPDIR/$NOME.desktop"
        cp assets/icones/app/256.png "$APPDIR/$NOME.png"
        ln -sf "$NOME.png" "$APPDIR/.DirIcon"
        nome_appimage="Guia_do_Exilado-${VERSAO}-${ARQ}.AppImage"
        # Sem FUSE (CI, contêiner) o appimagetool roda extraído.
        APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARQ" VERSION="$VERSAO" \
            "$ferramenta" --no-appstream "$APPDIR" "$DIST/$nome_appimage" >/dev/null
        chmod +x "$DIST/$nome_appimage"
        gerados+=("$nome_appimage")
    else
        echo "pulando o AppImage: appimagetool não está no PATH (nem em APPIMAGETOOL)" >&2
    fi
fi

# ───────────── .tar.gz (o portátil sem instalador) ─────────────
if quer tar; then
    PASTA="$TRABALHO/$NOME-$VERSAO"
    mkdir -p "$PASTA"
    install -m755 "$BINARIO" "$PASTA/$NOME"
    cp empacotamento/linux/$NOME.desktop LICENSE NOTICE.md empacotamento/linux/LEIA.md "$PASTA/"
    cp assets/icones/app/256.png "$PASTA/$NOME.png"
    cp scripts/atalhos-cosmic.py "$PASTA/"
    nome_tar="${NOME}-${VERSAO}-linux-${ARQ}.tar.gz"
    tar -C "$TRABALHO" --owner=0 --group=0 -czf "$DIST/$nome_tar" "$NOME-$VERSAO"
    gerados+=("$nome_tar")
fi

if [ "${#gerados[@]}" -eq 0 ]; then
    echo "nenhum pacote gerado" >&2
    exit 1
fi

# A mesma conferência que o atualizador faz: o SHA-256 de cada arquivo.
( cd "$DIST" && sha256sum "${gerados[@]}" > SHA256SUMS )
echo "versão $VERSAO · glibc >= $GLIBC"
for arquivo in "${gerados[@]}"; do
    printf '  dist/%s (%s)\n' "$arquivo" "$(du -h "$DIST/$arquivo" | cut -f1)"
done
