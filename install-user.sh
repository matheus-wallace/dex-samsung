#!/usr/bin/env bash
# Install this user's Rust client, backend and USB watcher without root.
set -euo pipefail
serial=${1:?Usage: bash install-user.sh PHONE_SERIAL [ADB_PATH]}
adb_path=${2:-$HOME/Android/Sdk/platform-tools/adb}
[[ $serial =~ ^[A-Za-z0-9_.:-]+$ ]] || { echo 'Invalid phone serial' >&2; exit 1; }
[[ -x $adb_path ]] || { echo 'ADB executable not found' >&2; exit 1; }
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
cd "$repo_dir"
app_dir="$HOME/.local/share/dex-ubuntu"
bin_dir="$HOME/.local/bin"
unit_dir="$HOME/.config/systemd/user"
desktop_dir="$HOME/.local/share/applications"
extension_id="dex-ubuntu@matheus-wallace"
extension_dir="$HOME/.local/share/gnome-shell/extensions/$extension_id"
mkdir -p "$bin_dir" "$app_dir/tools" "$unit_dir" "$desktop_dir"
mkdir -p "$extension_dir"
unit="$unit_dir/dex-ubuntu.service"
if [[ -f $unit ]] && ! grep -q '^# Managed by DeX Ubuntu$' "$unit"; then
    echo 'Refusing to replace an unrelated existing systemd unit' >&2
    exit 1
fi
for binary in dex-desktop dex-diagnose dex-usb-watch; do
    install -m 755 "target/release/$binary" "$bin_dir/$binary"
done
cp -a tools/scrcpy-linux-x86_64-v5.0.1 "$app_dir/tools/"
mkdir -p "$app_dir/tools/scrcpy-android17-build"
install -m 644 tools/scrcpy-android17-build/scrcpy-server "$app_dir/tools/scrcpy-android17-build/scrcpy-server"
if [[ -d tools/vaapi ]]; then cp -a tools/vaapi "$app_dir/tools/"; fi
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
Icon=$app_dir/tools/scrcpy-linux-x86_64-v5.0.1/scrcpy.png
Terminal=false
Categories=Utility;
Actions=Stop;

[Desktop Action Stop]
Name=Parar DeX Ubuntu
Exec=/usr/bin/systemctl --user stop dex-ubuntu.service
EOF
systemd-analyze --user verify "$unit"
systemctl --user daemon-reload
systemctl --user enable dex-ubuntu.service
if command -v gnome-extensions >/dev/null 2>&1; then
    install -m 644 gnome-extension/metadata.json "$extension_dir/metadata.json"
    install -m 644 gnome-extension/extension.js "$extension_dir/extension.js"
    enabled_extensions=$(gsettings get org.gnome.shell enabled-extensions)
    if [[ $enabled_extensions != *"$extension_id"* ]]; then
        gsettings set org.gnome.shell enabled-extensions "${enabled_extensions%]}, '$extension_id']"
    fi
    gnome-extensions enable "$extension_id" || true
fi
systemctl --user start dex-ubuntu.service
echo 'Installed and started. The DeX indicator appears in the GNOME top bar.'
