#!/usr/bin/env bash
# Packages previously built Linux x86-64 binaries and the patched Android server.
set -euo pipefail
version=${1:?Usage: bash tools/package-release.sh VERSION [OUTPUT_DIRECTORY] [tar|deb]}
format=${3:-tar}
[[ $version =~ ^[A-Za-z0-9][A-Za-z0-9._~+-]*$ ]] || { echo 'Invalid version' >&2; exit 1; }
case "$format" in
    tar) ;;
    deb) dpkg --validate-version "$version" ;;
    *) echo 'Format must be tar or deb' >&2; exit 1 ;;
esac
output_dir=${2:-dist}
mkdir -p "$output_dir"
output_dir=$(realpath -- "$output_dir")
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_dir"

package="dex-ubuntu-$version-linux-x86_64"
stage=$(mktemp -d)
trap 'rm -r -- "$stage"' EXIT
root="$stage/$package"
if [[ $format == deb ]]; then
    root="$stage/deb/usr/lib/dex-ubuntu"
fi
mkdir -p "$root/target/release" "$root/tools/scrcpy-android17-build"
install -m 755 install-user.sh "$root/install-user.sh"
install -m 755 target/release/dex-{desktop,diagnose,usb-watch} "$root/target/release/"
install -m 644 tools/scrcpy-android17-build/scrcpy-server "$root/tools/scrcpy-android17-build/"
cp -a tools/scrcpy-linux-x86_64-v5.0.1 "$root/tools/"
cp -a gnome-extension backend "$root/"
cp tools/{build-android17-server.sh,scrcpy-pr7055.patch,scrcpy-v5.0.1-source.tar.gz} "$root/tools/"
cat > "$root/LEIA-ME.txt" <<'EOF'
DeX Ubuntu — prévia para Ubuntu GNOME de 64 bits (x86-64)

Conecte um telefone Android por USB, habilite a depuração USB nas opções
do desenvolvedor e autorize este computador no telefone. Depois rode:

    bash install-user.sh

O instalador registra o serviço e o indicador para o usuário atual.
Em uma sessão GNOME que ainda não conhece a extensão, saia e entre
na conta para carregar o indicador no painel superior.

Para indicar o telefone e um ADB específico:
    bash install-user.sh SERIAL /caminho/para/adb

Para parar e desabilitar a abertura automática:
    systemctl --user disable --now dex-ubuntu.service
EOF
if [[ $format == deb ]]; then
    mkdir -p "$stage/deb/DEBIAN" "$stage/deb/usr/share/applications"
    cat > "$stage/deb/DEBIAN/control" <<EOF
Package: dex-ubuntu
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: DeX Ubuntu contributors
Depends: libc6 (>= 2.39), libgcc-s1, libudev1, procps, systemd, util-linux
Recommends: android-sdk-platform-tools-common, gnome-shell, libgl1, gvfs-backends, libnotify-bin
Suggests: intel-media-va-driver, mesa-va-drivers
Homepage: https://github.com/matheus-wallace/dex-samsung
Description: Android desktop session over USB for Ubuntu
 Connect an authorized Android phone and open DeX Ubuntu Setup to enable
 the USB watcher and GNOME panel indicator for the current user.
EOF
    cat > "$stage/deb/usr/share/applications/dex-ubuntu-setup.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=DeX Ubuntu Setup
Name[pt_BR]=Configurar DeX Ubuntu
Comment=Set up USB detection and the DeX indicator for this account
Exec=/usr/lib/dex-ubuntu/install-user.sh
Icon=/usr/lib/dex-ubuntu/gnome-extension/dex.png
Terminal=true
Categories=Utility;
EOF
    artifact="dex-ubuntu_${version//\~/-}_amd64.deb"
    dpkg-deb --root-owner-group --build "$stage/deb" "$output_dir/$artifact"
else
    artifact="$package.tar.gz"
    tar -C "$stage" -czf "$output_dir/$artifact" "$package"
fi
cd "$output_dir"
sha256sum "$artifact" > "$artifact.sha256"
printf 'Installer: %s/%s\n' "$output_dir" "$artifact"
