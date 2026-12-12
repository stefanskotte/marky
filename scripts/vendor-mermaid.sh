#!/usr/bin/env bash
# Rebuilds Marky/Resources/mermaid.min.js: Mermaid's single-file browser build. It is app-only (not
# in Quick Look) and is loaded into a hidden web view only when a document has a ```mermaid block
# (see Marky/MermaidRenderer.swift).
# Also writes Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt: the licenses of Mermaid and of the
# packages its build includes (as npm installs them for that version).
# Usage: scripts/vendor-mermaid.sh   (needs npm and python3; the version is pinned below)
set -euo pipefail
MERMAID=12.4.1

repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
npm pack --silent "mermaid@$MERMAID" >/dev/null
tar xzf "mermaid-$MERMAID.tgz"

out="$repo/Marky/Resources/mermaid.min.js"
{
  echo "/*! Mermaid $MERMAID (MIT) with its bundled dependencies, see THIRD-PARTY-LICENSES.txt; fetched by scripts/vendor-mermaid.sh */"
  cat package/dist/mermaid.min.js
} > "$out"
echo "wrote $out ($(wc -c < "$out" | tr -d ' ') bytes)"

npm init -y >/dev/null
npm install --silent --no-audit --no-fund --omit=dev "mermaid@$MERMAID" >/dev/null
lic="$repo/Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt"
python3 - "$MERMAID" > "$lic" <<'PY'
import glob, json, os, sys
bar = "=" * 64
print(f"Mermaid {sys.argv[1]} and the packages its single-file build includes, with their licenses.")
print("Where a package offers a choice of licenses, Marky uses it under the first one named.")
print("elkjs is used under the Eclipse Public License 2.0; its source is at https://github.com/kieler/elkjs\n")
seen = {}
for pj in sorted(glob.glob("node_modules/**/package.json", recursive=True)):
    d = os.path.dirname(pj)
    try:
        j = json.load(open(pj))
    except Exception:
        continue
    name, version = j.get("name"), j.get("version")
    if not name or not version or not d.endswith(name) or (name, version) in seen:
        continue
    files = [f for f in glob.glob(d + "/*") if os.path.basename(f).upper().startswith(("LICENSE", "LICENCE", "COPYING"))]
    text = open(files[0], encoding="utf-8", errors="replace").read().strip() if files else ""
    repo = j.get("repository")
    repo = repo.get("url", "") if isinstance(repo, dict) else (repo or "")
    seen[(name, version)] = (j.get("license") or "see below", repo.replace("git+", ""), text)
for (name, version), (license, repo, text) in sorted(seen.items(), key=lambda kv: (kv[0][0] != "mermaid", kv[0])):
    print(bar)
    print(f"{name} {version} ({license})")
    if repo:
        print(repo)
    print(bar + "\n")
    print((text or f"License: {license}") + "\n")
PY
echo "wrote $lic ($(wc -c < "$lic" | tr -d ' ') bytes)"
