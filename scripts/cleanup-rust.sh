#!/usr/bin/env bash
# Remove everything that was downloaded / generated to build nitrosh with Rust:
#   - this repo's build output            ./target            (~4 GB)
#   - the Rust toolchain (rustup + cargo)  ~/.rustup ~/.cargo  (~700 MB, incl. crate cache)
#   - the `. "$HOME/.cargo/env"` lines rustup added to shell profiles
#     (profile files that rustup created and that end up empty are deleted)
#
# The installed nitrosh binary (~/.local/bin/nitrosh) and its agent configs are NOT touched,
# so nitrosh keeps working after cleanup. To remove nitrosh itself: `nitrosh uninstall`.
#
# Usage: scripts/cleanup-rust.sh [-y]     (-y skips the confirmation prompt)
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ASSUME_YES=0
[[ "${1:-}" == "-y" || "${1:-}" == "--yes" ]] && ASSUME_YES=1

PROFILES=("$HOME/.zshenv" "$HOME/.zprofile" "$HOME/.zshrc" "$HOME/.profile" "$HOME/.bash_profile" "$HOME/.bashrc")

size() { [[ -e "$1" ]] && du -sh "$1" 2>/dev/null | cut -f1 || echo "-"; }

echo "This will delete:"
printf '  %-40s %s\n' "$REPO/target" "$(size "$REPO/target")"
printf '  %-40s %s\n' "$HOME/.rustup" "$(size "$HOME/.rustup")"
printf '  %-40s %s\n' "$HOME/.cargo" "$(size "$HOME/.cargo")"
for p in "${PROFILES[@]}"; do
  if [[ -f "$p" ]] && grep -qF '.cargo/env' "$p"; then
    echo "  rustup line in $p"
  fi
done

if [[ -x "$HOME/.local/bin/nitrosh" ]]; then
  echo "Kept: $HOME/.local/bin/nitrosh (installed nitrosh keeps working)"
else
  echo "Note: nitrosh is not installed to ~/.local/bin; run './target/release/nitrosh install' first"
  echo "      if you want to keep using it after cleanup."
fi

if [[ $ASSUME_YES -ne 1 ]]; then
  read -r -p "Proceed? [y/N] " ans
  [[ "$ans" =~ ^[Yy]$ ]] || { echo "Aborted."; exit 1; }
fi

# 1. Build output
rm -rf "$REPO/target"

# 2. Toolchain: prefer rustup's own uninstaller (also strips its profile lines).
RUSTUP="$HOME/.cargo/bin/rustup"
if [[ -x "$RUSTUP" ]]; then
  "$RUSTUP" self uninstall -y >/dev/null 2>&1 || true
fi
rm -rf "$HOME/.rustup" "$HOME/.cargo"

# 3. Any leftover `. "$HOME/.cargo/env"` lines; delete profile files left empty.
for p in "${PROFILES[@]}"; do
  [[ -f "$p" ]] || continue
  if grep -qF '.cargo/env' "$p"; then
    tmp="$(mktemp)"
    grep -vF '.cargo/env' "$p" > "$tmp" || true
    cat "$tmp" > "$p"
    rm -f "$tmp"
  fi
  if [[ ! -s "$p" ]] || ! grep -q '[^[:space:]]' "$p"; then
    rm -f "$p"
    echo "Removed empty $p"
  fi
done

echo "Rust cleanup complete. Open a new terminal so PATH no longer includes ~/.cargo/bin."
