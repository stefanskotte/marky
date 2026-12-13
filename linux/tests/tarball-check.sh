#!/bin/bash
# Installs the tarball as a normal user in a clean container and checks that what the desktop
# launches points at the installed binary by its absolute path (~/.local/bin isn't always on the
# session's PATH), and that the Dolphin service menu is executable (KIO ignores user service
# menus that aren't). Usage (on the host): linux/tests/tarball-check.sh [ubuntu:24.04]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH="$(docker info --format '{{.Architecture}}' | sed 's/aarch64/arm64/;s/x86_64/amd64/')"
docker run --rm --platform "linux/$ARCH" -v "$ROOT":/src "${1:-ubuntu:24.04}" bash -c '
set -e
useradd -m tester
su tester -c "
	set -e
	cd /tmp && tar xzf /src/linux/dist/marky-*-$(uname -m).tar.gz && cd marky-*/
	./install.sh >/dev/null
	S=\$HOME/.local/share
	fail=0
	for f in \$S/applications/dk.enhance_it.Marky.desktop \$S/thumbnailers/marky.thumbnailer \$S/kio/servicemenus/marky-quickview.desktop; do
		if grep -E \"^(Try)?Exec=marky\" \$f; then echo \"FAIL: relative marky in \$f\"; fail=1; fi
		grep -q \"Exec=\$HOME/.local/bin/marky\" \$f || { echo \"FAIL: no absolute Exec in \$f\"; fail=1; }
	done
	[ -x \$S/kio/servicemenus/marky-quickview.desktop ] || { echo \"FAIL: service menu not executable\"; fail=1; }
	[ \$fail = 0 ] && echo \"tarball install: ok\"
	exit \$fail
"'
