#!/bin/sh
# nitrosh installer for macOS and Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.sh | sh
#
# Downloads the prebuilt binary for this OS/CPU from GitHub Releases, verifies its SHA-256,
# installs it to ~/.local/bin/nitrosh, and registers the nitrosh MCP server with every AI agent
# it detects (Claude Code, Claude Desktop, Cursor, Codex CLI, Windsurf, OpenCode, ...).
# Existing agent configs are backed up as *.nitrosh.bak. Nothing blocks the agents' own shells.
#
# Options (pass after `sh -s --`):
#   --only claude-code,cursor   configure only these agents
#   --no-rules                  register the MCP server only (skip the short "prefer nitrosh" rules)
#   --no-agents                 install the binary only
#   --dry-run                   show what would change
# Environment: NITROSH_VERSION=v0.1.0 (default: latest), NITROSH_INSTALL_DIR=~/.local/bin
set -eu

REPO="ashishjeswani/nitrosh"
INSTALL_DIR="${NITROSH_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${NITROSH_VERSION:-latest}"
RULES="--with-rules"
AGENTS=1
DRY=""
EXTRA=""

while [ $# -gt 0 ]; do
  case "$1" in
    --only) EXTRA="$EXTRA --only $2"; shift ;;
    --only=*) EXTRA="$EXTRA --only ${1#--only=}" ;;
    --no-rules) RULES="" ;;
    --no-agents) AGENTS=0 ;;
    --dry-run) DRY="--dry-run" ;;
    -h|--help) sed -n '2,17p' "$0" 2>/dev/null || true; exit 0 ;;
    *) echo "nitrosh: unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

say() { printf '%s\n' "nitrosh: $*" >&2; }
die() { say "error: $*"; exit 1; }

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  *) die "unsupported OS $(uname -s); on Windows use install.ps1" ;;
esac
case "$(uname -m)" in
  arm64|aarch64) arch=arm64 ;;
  x86_64|amd64) arch=x86_64 ;;
  *) die "unsupported CPU $(uname -m)" ;;
esac
# Rosetta: prefer the native arm64 build on Apple Silicon.
if [ "$os" = macos ] && [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
  arch=arm64
fi
asset="nitrosh-$os-$arch"

if [ "$VERSION" = latest ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi
base="${NITROSH_DOWNLOAD_BASE:-$base}"   # mirror / testing override
case "$base" in https://*) proto="--proto =https --tlsv1.2" ;; *) proto="" ;; esac

if [ "${base#file://}" != "$base" ]; then
  fetch() { cp "${1#file://}" "$2"; }       # local mirror: no network tool needed
elif command -v curl >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  fetch() { curl -fsSL $proto --retry 3 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
else
  die "need curl or wget"
fi

if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  die "need sha256sum or shasum to verify the download"
fi

tmp="$(mktemp -d 2>/dev/null || mktemp -d -t nitrosh)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading $asset ($VERSION)"
fetch "$base/$asset" "$tmp/nitrosh" || die "download failed: $base/$asset"
fetch "$base/SHA256SUMS.txt" "$tmp/SHA256SUMS.txt" || die "download failed: $base/SHA256SUMS.txt"

expected="$(awk -v a="$asset" '$2 == a || $2 == "*"a {print $1}' "$tmp/SHA256SUMS.txt")"
[ -n "$expected" ] || die "no checksum for $asset in SHA256SUMS.txt"
actual="$(sha256 "$tmp/nitrosh")"
[ "$expected" = "$actual" ] || die "checksum mismatch for $asset (expected $expected, got $actual)"
say "checksum verified"

chmod +x "$tmp/nitrosh"
if [ "$os" = macos ]; then xattr -d com.apple.quarantine "$tmp/nitrosh" 2>/dev/null || true; fi

if [ -n "$DRY" ]; then
  say "dry run: would install to $INSTALL_DIR/nitrosh"
  dest="$tmp/nitrosh"
else
  mkdir -p "$INSTALL_DIR"
  # Rename over the old file so a running MCP server keeps its inode.
  cp "$tmp/nitrosh" "$INSTALL_DIR/.nitrosh.new"
  mv -f "$INSTALL_DIR/.nitrosh.new" "$INSTALL_DIR/nitrosh"
  dest="$INSTALL_DIR/nitrosh"
  say "installed $("$dest" --version) -> $dest"
fi

if [ "$AGENTS" = 1 ]; then
  # shellcheck disable=SC2086
  "$dest" install --no-copy $RULES $DRY $EXTRA
fi

case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) say "tip: add $INSTALL_DIR to PATH to use 'nitrosh' in a terminal (agents already use the full path):"
     say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.zshrc" ;;
esac
say "done. Restart your AI agent (Claude Code: run /mcp or start a new session) to load nitrosh."
