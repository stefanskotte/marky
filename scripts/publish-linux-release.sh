#!/bin/bash
# Publishes a Linux release: tags linux-v<version> and creates a GitHub release with the packages
# from linux/dist/ (built beforehand with linux/dev.sh package, per architecture). The Mac
# release (publish-release.sh, appcast.xml) is not touched, and the release is never marked
# "latest", so the Mac download stays the latest release.
#
#   scripts/publish-linux-release.sh <version> <release-notes.md> [--prerelease]
#
# <version> must equal the workspace version in linux/Cargo.toml.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REPO="stefanskotte/marky"

fail() { echo "publish-linux-release: $*" >&2; exit 1; }

[ $# -ge 2 ] || fail "usage: $0 <version> <release-notes.md> [--prerelease]"
VERSION="$1"; NOTES="$2"; PRERELEASE="${3:-}"
[ -z "$PRERELEASE" ] || [ "$PRERELEASE" = --prerelease ] || fail "unknown option $PRERELEASE"
[ -s "$NOTES" ] || fail "no release notes at $NOTES"
cd "$ROOT"
grep -q "^version = \"$VERSION\"" linux/Cargo.toml || fail "linux/Cargo.toml is not at version $VERSION"
[ -z "$(git status --porcelain)" ] || fail "uncommitted changes"

shopt -s nullglob
FILES=(linux/dist/marky_"$VERSION"-1_*.deb linux/dist/marky-"$VERSION"-1.*.rpm linux/dist/marky-"$VERSION"-*.tar.gz)
[ ${#FILES[@]} -gt 0 ] || fail "no packages for $VERSION in linux/dist (run linux/dev.sh package [amd64])"
echo "** Packages:"; printf '   %s\n' "${FILES[@]}"
( cd linux/dist && sha256sum "${FILES[@]##*/}" 2>/dev/null || shasum -a 256 "${FILES[@]##*/}" ) > "linux/dist/SHA256SUMS-$VERSION.txt"

TAG="linux-v$VERSION"
echo "** Tagging $TAG"
git tag -a "$TAG" -m "Marky for Linux $VERSION"
git push origin "$TAG"

echo "** Creating the GitHub release"
gh release create "$TAG" --repo "$REPO" --title "Marky for Linux $VERSION" --notes-file "$NOTES" \
	--latest=false ${PRERELEASE:+--prerelease} "${FILES[@]}" "linux/dist/SHA256SUMS-$VERSION.txt"
echo "** Done: https://github.com/$REPO/releases/tag/$TAG"
