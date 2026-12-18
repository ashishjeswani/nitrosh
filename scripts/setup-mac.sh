#!/usr/bin/env bash
# One-shot macOS / Linux setup:
#   1. installs a minimal Rust toolchain if missing (rustup, `minimal` profile: rustc + cargo only)
#   2. builds the optimized nitrosh binary
#   3. installs it to ~/.local/bin/nitrosh and registers it with detected AI agents
#      (Claude Code, Claude Desktop, Cursor, Codex, ...; existing configs get .nitrosh.bak backups)
#
# Usage: scripts/setup-mac.sh [install flags...]
#   e.g. scripts/setup-mac.sh --with-rules            # also add usage rules + PreToolUse hooks
#        scripts/setup-mac.sh --only claude-code      # configure only Claude Code
#        scripts/setup-mac.sh --dry-run               # preview, change nothing
# Afterwards, `scripts/cleanup-rust.sh` deletes the toolchain and build output (~4.5 GB);
# the installed nitrosh keeps working.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"

if ! command -v cargo >/dev/null 2>&1; then
  if [[ -f "$HOME/.cargo/env" ]]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
  else
    echo "Installing minimal Rust toolchain (rustup)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain stable
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
  fi
fi

echo "Building nitrosh (release)..."
cargo build --release --locked

echo
./target/release/nitrosh install "$@"
echo
./target/release/nitrosh doctor || true

case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) echo
     echo "Tip: add ~/.local/bin to PATH to run 'nitrosh' from a terminal:"
     echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.zshrc" ;;
esac
