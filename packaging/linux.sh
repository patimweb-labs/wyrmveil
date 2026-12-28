#!/usr/bin/env bash
# Richtet Wyrmveil für den eigenen Benutzer ein: Programm, Startmenü und Symbol.
# Liegt dem fertigen Paket als einrichten.sh bei.
set -euo pipefail
cd "$(dirname "$0")"
data=${XDG_DATA_HOME:-$HOME/.local/share}
bin=$HOME/.local/bin/wyrmveil
install -Dm755 wyrmveil "$bin"
install -Dm644 icon.png "$data/icons/hicolor/512x512/apps/wyrmveil.png"
install -d "$data/applications"
# Unter Wayland findet das Dock das Symbol nur über diese Datei.
sed "s|^Exec=.*|Exec=\"$bin\"|" wyrmveil.desktop > "$data/applications/wyrmveil.desktop"
if command -v update-desktop-database > /dev/null; then
    update-desktop-database -q "$data/applications"
fi
if command -v kbuildsycoca6 > /dev/null; then kbuildsycoca6 > /dev/null 2>&1 || true; fi
echo "Eingerichtet: $bin"
