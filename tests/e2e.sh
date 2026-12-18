#!/bin/sh
# End-to-end test: same steps, same output format on macOS, Linux and Windows (Git Bash).
#
#   tests/e2e.sh [path/to/nitrosh]        (default: target/release/nitrosh[.exe])
#
# 1. packages the binary as a release (asset + SHA256SUMS.txt) in a temp dir
# 2. runs the real one-line installer (install.sh, or install.ps1 on Windows) against it,
#    inside a throwaway HOME that contains Claude Code + Cursor configs
# 3. checks both agent configs now point at the installed binary, rules exist, no hooks
# 4. talks MCP to the installed binary (initialize, tools/list, run, run_batch)
# 5. uninstalls and checks the configs are clean again
# 6. runs `nitrosh bench` (before/after) and saves results to ${E2E_OUT:-e2e-results}/
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  MINGW*|MSYS*|CYGWIN*) os=windows ;;
  *) echo "unsupported OS $(uname -s)"; exit 1 ;;
esac
case "$(uname -m)" in arm64|aarch64) arch=arm64 ;; *) arch=x86_64 ;; esac
ext=""; [ "$os" = windows ] && ext=".exe"
asset="nitrosh-$os-$arch$ext"
BIN="${1:-$ROOT/target/release/nitrosh$ext}"
OUT="${E2E_OUT:-$ROOT/e2e-results}"

pass=0; fail=0
ok()   { pass=$((pass + 1)); printf '  PASS  %s\n' "$*"; }
bad()  { fail=$((fail + 1)); printf '  FAIL  %s\n' "$*"; }
check() { desc="$1"; shift; if "$@" >/dev/null 2>&1; then ok "$desc"; else bad "$desc"; fi; }

[ -x "$BIN" ] || { echo "binary not found: $BIN (build with: cargo build --release)"; exit 1; }
WORK="$(mktemp -d 2>/dev/null || mktemp -d -t nitrosh-e2e)"
trap 'rm -rf "$WORK"' EXIT INT TERM
DIST="$WORK/dist"; H="$WORK/home"
mkdir -p "$DIST" "$H/.claude" "$H/.cursor"
echo '{}' > "$H/.claude.json"
echo '{"mcpServers":{"other":{"command":"other-server"}}}' > "$H/.cursor/mcp.json"

echo "nitrosh e2e · $os/$arch · $("$BIN" --version)"

# 1. Package like a GitHub release.
cp "$BIN" "$DIST/$asset"
( cd "$DIST" && if command -v sha256sum >/dev/null 2>&1; then sha256sum "$asset"; else shasum -a 256 "$asset"; fi ) > "$DIST/SHA256SUMS.txt"
check "release packaged with SHA256SUMS.txt" test -s "$DIST/SHA256SUMS.txt"

# 2. Real installer, isolated from the user's own agent configs.
unset CLAUDE_CONFIG_DIR CODEX_HOME XDG_CONFIG_HOME XDG_DATA_HOME CURSOR_CONFIG_DIR 2>/dev/null || true
if [ "$os" = windows ]; then
  WH="$(cygpath -w "$H")"
  INSTALLED="$H/AppData/Local/nitrosh/nitrosh.exe"
  mkdir -p "$H/AppData/Local" "$H/AppData/Roaming"
  USERPROFILE="$WH" HOME="$H" LOCALAPPDATA="$WH\\AppData\\Local" APPDATA="$WH\\AppData\\Roaming" \
    NITROSH_DOWNLOAD_BASE="file:///$(cygpath -m "$DIST")" NITROSH_ONLY="claude-code,cursor" NITROSH_NO_METRICS=1 \
    powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$ROOT/install.ps1")" > "$WORK/install.log" 2>&1 \
    && ok "install.ps1 completed" || { bad "install.ps1 completed"; cat "$WORK/install.log"; }
else
  INSTALLED="$H/.local/bin/nitrosh"
  HOME="$H" NITROSH_DOWNLOAD_BASE="file://$DIST" NITROSH_NO_METRICS=1 \
    sh "$ROOT/install.sh" --only claude-code,cursor > "$WORK/install.log" 2>&1 \
    && ok "install.sh completed" || { bad "install.sh completed"; cat "$WORK/install.log"; }
fi
check "checksum verified by installer" grep -q "checksum verified" "$WORK/install.log"
check "binary installed at $(basename "$(dirname "$INSTALLED")")/$(basename "$INSTALLED")" test -x "$INSTALLED"

# 3. Agent configs.
check "Claude Code config registers nitrosh" grep -q '"nitrosh"' "$H/.claude.json"
check "Cursor config registers nitrosh" grep -q '"nitrosh"' "$H/.cursor/mcp.json"
check "Cursor keeps its existing servers" grep -q '"other-server"' "$H/.cursor/mcp.json"
check "config points at the installed binary" grep -q "nitrosh$ext\"" "$H/.claude.json"
check "Claude Code rules written" test -f "$H/.claude/rules/nitrosh.md"
check "no blocking hooks installed" sh -c "! grep -q 'hook claude-code' '$H/.claude/settings.json' 2>/dev/null"
check "config backup saved" sh -c "ls '$H'/.claude.json*.bak '$H'/.claude.json.nitrosh.bak 2>/dev/null | grep -q ."

# 4. MCP over stdio, exactly like an agent.
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"e2e","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"run","arguments":{"cmd":"echo e2e-$((6*7))"}}}' \
  '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"run_batch","arguments":{"cmds":["echo batch-one","echo batch-two"]}}}' \
  | NITROSH_NO_METRICS=1 "$INSTALLED" mcp > "$WORK/mcp.out" 2>/dev/null || true
check "MCP initialize" grep -q '"id":1' "$WORK/mcp.out"
check "MCP exposes run, run_batch, session" sh -c "grep -q '\"run_batch\"' '$WORK/mcp.out' && grep -q '\"session\"' '$WORK/mcp.out'"
check "MCP run returns output" grep -q 'e2e-42' "$WORK/mcp.out"
check "MCP run_batch returns all jobs" sh -c "grep -q 'batch-one' '$WORK/mcp.out' && grep -q 'batch-two' '$WORK/mcp.out'"

# 5. Uninstall.
if [ "$os" = windows ]; then
  USERPROFILE="$WH" HOME="$H" LOCALAPPDATA="$WH\\AppData\\Local" APPDATA="$WH\\AppData\\Roaming" "$INSTALLED" uninstall > "$WORK/uninstall.log" 2>&1 || true
else
  HOME="$H" "$INSTALLED" uninstall > "$WORK/uninstall.log" 2>&1 || true
fi
check "uninstall removes nitrosh from Claude Code" sh -c "! grep -q '\"nitrosh\"' '$H/.claude.json'"
check "uninstall keeps other Cursor servers" grep -q '"other-server"' "$H/.cursor/mcp.json"

# 6. Before/after benchmark (same workloads everywhere).
mkdir -p "$OUT"
if "$BIN" bench --runs "${E2E_RUNS:-3}" --out-dir "$OUT" ${E2E_LABEL:+--label "$E2E_LABEL"} > "$WORK/bench.md" 2>"$WORK/bench.err"; then
  ok "benchmark completed"
  if grep -q "⚠️" "$WORK/bench.md"; then bad "nitrosh output identical to sh for every workload"; else ok "nitrosh output identical to sh for every workload"; fi
else
  bad "benchmark completed"; cat "$WORK/bench.err"
fi

echo
cat "$WORK/bench.md" 2>/dev/null || true
echo
echo "e2e $os/$arch: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
