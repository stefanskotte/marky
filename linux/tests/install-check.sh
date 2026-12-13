#!/bin/bash
# Installs the built package into a clean distribution container and runs it: thumbnail, viewer
# and quick view, with screenshots in linux/shots/pkg-<distro>-*.png.
# Usage (on the host): linux/tests/install-check.sh ubuntu:24.04|fedora:41 [arch]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DISTRO="$1"; ARCH="${2:-}"
NAME="$(echo "$DISTRO" | tr ':.' '--')"
[ -n "$ARCH" ] || ARCH="$(docker info --format '{{.Architecture}}' | sed 's/aarch64/arm64/;s/x86_64/amd64/')"
PLATFORM=(--platform "linux/$ARCH")
docker run --rm ${PLATFORM[@]+"${PLATFORM[@]}"} -v "$ROOT":/src -w /src/linux -e NAME="$NAME" -e VIEW_WAIT="${VIEW_WAIT:-8}" "$DISTRO" bash -c '
set -e
if command -v apt-get >/dev/null; then
	export DEBIAN_FRONTEND=noninteractive
	apt-get update -qq && apt-get install -y -qq ./dist/marky_*_$(dpkg --print-architecture).deb xvfb xauth x11-utils xdotool imagemagick dbus-x11 fonts-dejavu >/dev/null
else
	dnf install -y -q ./dist/marky-*.$(uname -m).rpm xorg-x11-server-Xvfb xdotool ImageMagick dbus-daemon dbus-x11 dejavu-sans-fonts >/dev/null
fi
echo "installed: $(marky --version)"
marky --thumbnail /src/Samples/Welcome.md /src/linux/shots/pkg-$NAME-thumb.png 256 && echo "thumbnail ok"
Xvfb :99 -screen 0 1280x900x24 >/dev/null 2>&1 & export DISPLAY=:99; sleep 1
export GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 GTK_A11Y=none WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
dbus-run-session -- bash -c "
	marky /src/Samples/Mermaid.md & sleep ${VIEW_WAIT:-8}
	import -window root /src/linux/shots/pkg-$NAME-viewer.png
	marky --quick /src/Samples/WaveDrom.md; sleep 4
	import -window root /src/linux/shots/pkg-$NAME-quick.png
	echo windows: \$(xdotool search --onlyvisible --name . getwindowname %@ | tr \"\n\" \"|\")
	kill %1"
'
