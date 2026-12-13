#!/bin/bash
# Build, test and screenshot Marky for Linux inside Docker (works on macOS).
#
#   linux/dev.sh build                       cargo build
#   linux/dev.sh test [cargo test args]      cargo test (under a virtual display)
#   linux/dev.sh shot <name> [env VAR=x ...] -- <marky args>
#                                            run marky under Xvfb, save linux/shots/<name>.png
#   linux/dev.sh shots                       the standard set (see below)
#   linux/dev.sh shell                       a shell in the image
#
# The repository root is mounted at /src; build output lives in a Docker volume.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE=marky-linux-dev
cd "$ROOT"

docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -t "$IMAGE" linux

DOCKER_ENV=()
run() {
	docker run --rm -i ${DOCKER_ENV[@]+"${DOCKER_ENV[@]}"} -v "$ROOT":/src -v marky-linux-target:/target -v marky-linux-cargo:/opt/cargo/registry \
		-e CARGO_TARGET_DIR=/target -e RUST_BACKTRACE=1 -w /src/linux "$IMAGE" bash -c "$1"
}

# Starts Xvfb and a session bus, then runs the given commands.
XSESSION='Xvfb :99 -screen 0 1280x900x24 -nolisten tcp >/dev/null 2>&1 & export DISPLAY=:99; for i in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done; export GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 GTK_A11Y=none;
# Docker cannot create the namespaces WebKit sandboxes its web process with; test container only.
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1;'

shot() {
	local name="$1"; shift
	DOCKER_ENV=()
	while [ $# -gt 0 ] && [ "$1" != -- ]; do DOCKER_ENV+=(-e "$1"); shift; done
	[ "${1:-}" = -- ] && shift
	local args
	args=$(printf '%q ' "$@")
	mkdir -p "$ROOT/linux/shots"
	run "$XSESSION cargo build -q -p marky && dbus-run-session -- bash -c '
		/target/debug/marky $args & pid=\$!
		timeout 30 xdotool search --sync --onlyvisible --name . >/dev/null 2>&1 || echo \"no window after 30 s\"
		sleep \${SHOT_WAIT:-3}
		if [ -n \"\${SHOT_DURING:-}\" ]; then bash -c \"\$SHOT_DURING\"; sleep \${SHOT_AFTER:-2}; fi
		import -window root /src/linux/shots/$name.png
		xdotool search --onlyvisible --name . getwindowname %@ 2>/dev/null | sed \"s/^/window: /\"
		kill \$pid 2>/dev/null; wait \$pid 2>/dev/null || true'"
	echo "linux/shots/$name.png"
}

case "${1:-}" in
	build) run "cargo build" ;;
	test) shift; run "$XSESSION dbus-run-session -- cargo test $*" ;;
	shot) shift; shot "$@" ;;
	shots)
		shot hello -- ;;
	package)
		# .deb, .rpm and .tar.gz for this machine's architecture, or another with
		# `linux/dev.sh package amd64` (runs the image under emulation). Output: linux/dist/.
		ARCH="${2:-}"
		if [ -n "$ARCH" ]; then
			docker build -q --platform "linux/$ARCH" -t "$IMAGE-$ARCH" linux >/dev/null
			IMAGE="$IMAGE-$ARCH"
			run_image() { docker run --rm -i --platform "linux/$ARCH" -v "$ROOT":/src -v "marky-linux-target-$ARCH":/target \
				-v "marky-linux-cargo-$ARCH":/opt/cargo/registry -e CARGO_TARGET_DIR=/target -w /src/linux "$IMAGE" bash -c "$1"; }
		else
			run_image() { run "$1"; }
		fi
		run_image 'set -e
			cargo build --release -p marky
			V=$(cargo metadata --no-deps --format-version 1 | sed -n "s/.*\"name\":\"marky\",\"version\":\"\([^\"]*\)\".*/\1/p")
			A=$(uname -m)
			mkdir -p dist
			cargo deb -p marky --no-build -o dist/
			cargo generate-rpm -p app --target-dir /target -o dist/
			T=$(mktemp -d)/marky-$V-$A; mkdir -p $T/icons
			cp /target/release/marky data/install.sh data/dk.enhance_it.Marky.desktop data/marky.thumbnailer data/marky-quickview.desktop $T/
			for s in 16 32 64 128 256 512; do cp data/icons/hicolor/${s}x${s}/apps/dk.enhance_it.Marky.png $T/icons/${s}x${s}.png; done
			cp ../LICENSE ../Shared/Resources/THIRD-PARTY-LICENSES.txt ../Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt $T/
			tar -C $(dirname $T) -czf dist/marky-$V-$A.tar.gz $(basename $T)
			ls -la dist/' ;;
	timing)
		# Release build: time from start to the first page, cold (first run) and warm (two more).
		shift
		run "$XSESSION cargo build -q --release -p marky && dbus-run-session -- bash -c '
			for i in 1 2 3; do
				MARKY_DEBUG=1 timeout 8 /target/release/marky ${*:---quick /src/README.md} 2>&1 | grep -m5 \"marky: \" &
				wait
			done'" ;;
	bwrap-thumb)
		# Privileged only here: Docker otherwise blocks the namespaces bubblewrap needs.
		docker run --rm -v "$ROOT":/src -v marky-linux-target:/target -v marky-linux-cargo:/opt/cargo/registry \
			-e CARGO_TARGET_DIR=/target --privileged -w /src/linux "$IMAGE" bash -c \
			"cargo build -q -p marky && bash tests/thumbnail-bwrap.sh /target/debug/marky /src/Samples/Welcome.md /src/linux/shots/thumb-bwrap.png 256 && echo 'linux/shots/thumb-bwrap.png'" ;;
	shell) docker run --rm -it -v "$ROOT":/src -v marky-linux-target:/target -v marky-linux-cargo:/opt/cargo/registry \
		-e CARGO_TARGET_DIR=/target -w /src/linux "$IMAGE" bash ;;
	*) sed -n 2,11p "$0"; exit 1 ;;
esac
