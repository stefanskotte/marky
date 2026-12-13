#!/bin/sh
# Installs Marky for the current user (no root): ~/.local/bin and ~/.local/share.
# Needs GTK 4.12+, libadwaita 1.4+ and WebKitGTK 6.0 from your distribution.
#   ./install.sh            install
#   ./install.sh --remove   uninstall
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="$HOME/.local/bin"
SHARE="${XDG_DATA_HOME:-$HOME/.local/share}"

files() {
	echo "$BIN/marky"
	echo "$SHARE/applications/dk.enhance_it.Marky.desktop"
	echo "$SHARE/thumbnailers/marky.thumbnailer"
	echo "$SHARE/kio/servicemenus/marky-quickview.desktop"
	for s in 16 32 64 128 256 512; do echo "$SHARE/icons/hicolor/${s}x${s}/apps/dk.enhance_it.Marky.png"; done
}

if [ "${1:-}" = --remove ]; then
	files | while read -r f; do rm -f "$f"; done
	echo "Marky removed. (Quick view in Files: delete ~/.local/share/nautilus/scripts/Quick view (Marky).)"
	exit 0
fi

install -Dm755 "$HERE/marky" "$BIN/marky"
install -Dm644 "$HERE/dk.enhance_it.Marky.desktop" "$SHARE/applications/dk.enhance_it.Marky.desktop"
install -Dm644 "$HERE/marky.thumbnailer" "$SHARE/thumbnailers/marky.thumbnailer"
install -Dm644 "$HERE/marky-quickview.desktop" "$SHARE/kio/servicemenus/marky-quickview.desktop"
for s in 16 32 64 128 256 512; do
	install -Dm644 "$HERE/icons/${s}x${s}.png" "$SHARE/icons/hicolor/${s}x${s}/apps/dk.enhance_it.Marky.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$SHARE/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$SHARE/icons/hicolor" 2>/dev/null || true
echo "Marky installed to $BIN/marky."
case ":$PATH:" in *":$BIN:"*) ;; *) echo "Add $BIN to your PATH to run 'marky' from a terminal." ;; esac
