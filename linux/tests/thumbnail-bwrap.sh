#!/bin/bash
# Runs the thumbnailer the way GNOME does: in bubblewrap, no network, no display, a clean
# environment, read-only system, only the input file and the output folder visible.
# Usage (inside the dev image, privileged): thumbnail-bwrap.sh <marky binary> <input.md> <output.png> <size>
set -euo pipefail
BIN="$1"; IN="$(realpath "$2")"; OUT="$3"; SIZE="$4"
OUTDIR="$(dirname "$(realpath -m "$OUT")")"
mkdir -p "$OUTDIR"
bwrap --ro-bind /usr /usr --ro-bind /etc /etc \
	--symlink usr/lib /lib --symlink usr/bin /bin --symlink usr/sbin /sbin \
	$( [ -d /usr/lib64 ] && echo --symlink usr/lib64 /lib64 ) \
	--proc /proc --dev /dev --tmpfs /tmp \
	--ro-bind "$BIN" /marky --ro-bind "$IN" "$IN" --bind "$OUTDIR" "$OUTDIR" \
	--unshare-all --die-with-parent --clearenv --setenv PATH /usr/bin \
	/marky --thumbnail "$IN" "$OUT" "$SIZE"
