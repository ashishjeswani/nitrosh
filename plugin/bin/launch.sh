#!/bin/sh
# Starts the nitrosh MCP server for the Claude Code plugin.
# Uses an existing nitrosh if installed; otherwise downloads the verified release binary once
# into the plugin's data directory. stdout is reserved for MCP: every log line goes to stderr.
set -eu
REPO="ashishjeswani/nitrosh"
log() { printf '%s\n' "nitrosh-plugin: $*" >&2; }

for c in "${NITROSH_BIN:-}" "$HOME/.local/bin/nitrosh" "$(command -v nitrosh 2>/dev/null || true)"; do
  if [ -n "$c" ] && [ -x "$c" ]; then exec "$c" mcp; fi
done

data="${NITROSH_PLUGIN_DATA:-}"
case "$data" in ''|'${'*) data="${XDG_DATA_HOME:-$HOME/.local/share}/nitrosh-plugin" ;; esac
bin="$data/bin/nitrosh"

if [ ! -x "$bin" ]; then
  case "$(uname -s)" in Darwin) os=macos ;; Linux) os=linux ;; *) log "unsupported OS; install with install.ps1"; exit 1 ;; esac
  case "$(uname -m)" in arm64|aarch64) arch=arm64 ;; x86_64|amd64) arch=x86_64 ;; *) log "unsupported CPU"; exit 1 ;; esac
  asset="nitrosh-$os-$arch"
  base="${NITROSH_DOWNLOAD_BASE:-https://github.com/$REPO/releases/latest/download}"
  case "$base" in https://*) proto="--proto =https --tlsv1.2" ;; *) proto="" ;; esac
  mkdir -p "$data/bin"
  tmp="$data/bin/.download.$$"
  trap 'rm -f "$tmp" "$tmp.sums"' EXIT INT TERM
  log "downloading $asset (first run only)"
  curl -fsSL $proto --retry 3 -o "$tmp" "$base/$asset"
  curl -fsSL $proto --retry 3 -o "$tmp.sums" "$base/SHA256SUMS.txt"
  expected="$(awk -v a="$asset" '$2 == a || $2 == "*"a {print $1}' "$tmp.sums")"
  if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$tmp" | cut -d' ' -f1)"
  else actual="$(shasum -a 256 "$tmp" | cut -d' ' -f1)"; fi
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then log "checksum mismatch for $asset"; exit 1; fi
  chmod +x "$tmp"
  [ "$os" = macos ] && xattr -d com.apple.quarantine "$tmp" 2>/dev/null || true
  mv -f "$tmp" "$bin"
  rm -f "$tmp.sums"
fi
exec "$bin" mcp
