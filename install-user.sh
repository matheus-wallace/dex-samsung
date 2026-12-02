#!/usr/bin/env bash
# Install this user's Rust client, backend and USB watcher without root.
set -euo pipefail
if [[ $EUID -eq 0 ]]; then
    echo 'Run the DeX setup from your regular desktop account, without sudo.' >&2
    exit 1
fi
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
cd "$repo_dir"
app_dir="$HOME/.local/share/dex-ubuntu"
bin_dir="$HOME/.local/bin"
unit_dir="$HOME/.config/systemd/user"
desktop_dir="$HOME/.local/share/applications"
extension_id="dex-ubuntu@matheus-wallace"
extension_dir="$HOME/.local/share/gnome-shell/extensions/$extension_id"
if [[ $repo_dir == /usr/lib/dex-ubuntu ]]; then
    app_dir=$repo_dir
    bin_dir="$app_dir/target/release"
    icon_path="$app_dir/gnome-extension/dex.png"
else
    icon_path="$app_dir/dex.png"
fi
adb_path=${2:-$HOME/Android/Sdk/platform-tools/adb}
if [[ $# -lt 2 && ! -x $adb_path ]]; then
    adb_path="$repo_dir/tools/scrcpy-linux-x86_64-v5.0.1/adb"
fi
[[ -x $adb_path ]] || { echo 'ADB executable not found' >&2; exit 1; }
adb_path=$(realpath -- "$adb_path")
serial=${1:-}
if [[ -z $serial ]]; then
    devices=$("$adb_path" devices -l)
    mapfile -t phones < <(awk '$2 == "device" && $0 ~ /[[:space:]]usb:/ {print $1}' <<< "$devices")
    if [[ ${#phones[@]} -ne 1 ]]; then
        echo 'Connect one Android phone by USB and authorize USB debugging, or specify its serial.' >&2
        exit 1
    fi
    serial=${phones[0]}
fi
[[ $serial =~ ^[A-Za-z0-9_.:-]+$ ]] || { echo 'Invalid phone serial' >&2; exit 1; }
mkdir -p "$unit_dir" "$desktop_dir"
unit="$unit_dir/dex-ubuntu.service"
if [[ -f $unit ]] && ! grep -q '^# Managed by DeX Ubuntu$' "$unit"; then
    echo 'Refusing to replace an unrelated existing systemd unit' >&2
    exit 1
fi
if [[ $app_dir != "$repo_dir" ]]; then
    mkdir -p "$bin_dir" "$app_dir/tools/scrcpy-android17-build" "$app_dir/gnome-extension"
    install -m 644 gnome-extension/open-phone-files.js "$app_dir/gnome-extension/"
    for binary in dex-desktop dex-diagnose dex-usb-watch; do
        install -m 755 "target/release/$binary" "$bin_dir/$binary"
    done
    # Replace the executable inode so an open DeX window can keep running.
    cp -a --remove-destination tools/scrcpy-linux-x86_64-v5.0.1 "$app_dir/tools/"
    if [[ $adb_path == "$repo_dir/tools/scrcpy-linux-x86_64-v5.0.1/adb" ]]; then
        adb_path="$app_dir/tools/scrcpy-linux-x86_64-v5.0.1/adb"
    fi
    install -m 644 gnome-extension/dex.png "$icon_path"
    install -m 644 tools/scrcpy-android17-build/scrcpy-server "$app_dir/tools/scrcpy-android17-build/scrcpy-server"
    if [[ -d tools/vaapi ]]; then cp -a tools/vaapi "$app_dir/tools/"; fi
fi
if [[ -f $unit ]]; then cp -p "$unit" "$unit.backup"; fi
cat > "$unit" <<EOF
# Managed by DeX Ubuntu
[Unit]
Description=DeX Ubuntu - detectar celular USB autorizado
After=graphical-session-pre.target
PartOf=graphical-session.target

[Service]
Type=simple
WorkingDirectory=$app_dir
ExecStart=/usr/bin/flock --nonblock %t/dex-ubuntu-usb.lock "$bin_dir/dex-usb-watch" --serial "$serial" --adb "$adb_path" --desktop "$bin_dir/dex-desktop" --working-directory "$app_dir"
Restart=on-failure
RestartSec=5
KillMode=control-group
TimeoutStopSec=8

[Install]
WantedBy=graphical-session.target
EOF
cat > "$desktop_dir/dex-ubuntu.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=DeX Ubuntu
Comment=Conectar o desktop do celular por USB
Exec=/usr/bin/systemctl --user restart dex-ubuntu.service
Icon=$icon_path
Terminal=false
Categories=Utility;
Actions=PhoneFiles;Stop;

[Desktop Action PhoneFiles]
Name=Arquivos do celular
Exec=/usr/bin/gjs -m "$app_dir/gnome-extension/open-phone-files.js"

[Desktop Action Stop]
Name=Parar DeX Ubuntu
Exec=/usr/bin/systemctl --user stop dex-ubuntu.service
EOF
systemd-analyze --user verify "$unit"
systemctl --user daemon-reload
systemctl --user enable dex-ubuntu.service
systemctl --user start dex-ubuntu.service
if command -v gnome-extensions >/dev/null 2>&1; then
    mkdir -p "$extension_dir"
    install -m 644 gnome-extension/metadata.json "$extension_dir/metadata.json"
    install -m 644 gnome-extension/{extension,open-phone-files}.js "$extension_dir/"
    install -m 644 gnome-extension/dex.png "$extension_dir/dex.png"
    enabled_extensions=$(gsettings get org.gnome.shell enabled-extensions)
    if [[ $enabled_extensions != *"$extension_id"* ]]; then
        if [[ $enabled_extensions == '@as []' || $enabled_extensions == '[]' ]]; then
            enabled_extensions="['$extension_id']"
        else
            enabled_extensions="${enabled_extensions%]}, '$extension_id']"
        fi
        gsettings set org.gnome.shell enabled-extensions "$enabled_extensions"
    fi
    if ! gnome-extensions enable --quiet "$extension_id"; then
        echo 'DeX indicator enabled for the next GNOME login.'
    fi
fi
echo 'DeX USB watcher installed and started.'
