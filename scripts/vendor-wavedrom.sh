#!/usr/bin/env bash
# Rebuilds Shared/Resources/wavedrom.min.js: WaveDrom's DOM-free renderer (timing diagrams,
# register bit fields, logic assignments) bundled for JavaScriptCore, with the default skin only
# and a strict JSON5 parser (no eval). Exposes markyWaveDrom(source, index) -> SVG string.
# Usage: scripts/vendor-wavedrom.sh   (needs node/npx; versions are pinned below)
set -euo pipefail
WAVEDROM=3.11.1
JSON5=2.2.3
ESBUILD=0.24.0

repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
npm init -y >/dev/null
npm install --silent --no-audit --no-fund "wavedrom@$WAVEDROM" "json5@$JSON5" "esbuild@$ESBUILD"

cat > entry.js <<'EOF'
// wavedrom's package "exports" hide lib/, so its files are required by path.
const renderAny = require('./node_modules/wavedrom/lib/render-any.js');
const stringify = require('./node_modules/onml/stringify.js');
// The skin file exports { default: [...] }, the name -> skin map renderAny takes.
const skins = require('./node_modules/wavedrom/skins/default.js');
const JSON5 = require('json5');
globalThis.markyWaveDrom = function (source, index) {
  return stringify(renderAny(index, JSON5.parse(source), skins, false, false));
};
EOF

out="$repo/Shared/Resources/wavedrom.min.js"
{
  echo "/*! WaveDrom $WAVEDROM (MIT) + onml, tspan, logidrom, bit-field, json5 $JSON5 (MIT); built by scripts/vendor-wavedrom.sh */"
  npx esbuild entry.js --bundle --minify --format=iife --log-level=warning
} > "$out"
echo "wrote $out ($(wc -c < "$out" | tr -d ' ') bytes)"
