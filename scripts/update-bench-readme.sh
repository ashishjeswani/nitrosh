#!/bin/sh
# Replace the block between <!-- BENCH:START --> and <!-- BENCH:END --> in README.md
# with freshly rendered results:  scripts/update-bench-readme.sh results/*.json
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${NITROSH_BIN:-$ROOT/target/release/nitrosh}"
[ $# -gt 0 ] || { echo "usage: $0 bench-*.json"; exit 2; }
rendered="$(mktemp)"
"$BIN" bench --render "$@" > "$rendered"
awk -v f="$rendered" '
  /<!-- BENCH:START -->/ { print; while ((getline l < f) > 0) print l; skip = 1; next }
  /<!-- BENCH:END -->/   { skip = 0 }
  !skip { print }
' "$ROOT/README.md" > "$ROOT/README.md.tmp"
mv "$ROOT/README.md.tmp" "$ROOT/README.md"
rm -f "$rendered"
echo "README.md benchmark section updated from $# report(s)"
