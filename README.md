# ⚡ nitrosh

**Faster shell tool calls for AI coding agents: up to 60× on macOS (measured results for each OS below), and no more multi-second hangs when a command leaves a background process running.** nitrosh is one small binary that runs as an MCP server for Claude Code, Claude Desktop, Cursor, Codex CLI, Windsurf, OpenCode and 15+ other agents, on macOS, Linux and Windows.

Each time an agent runs a command, it normally starts a fresh shell and waits for it to exit. If a background process keeps the output pipe open, the agent can hang for tens of seconds. nitrosh stays running instead:

- **Zero-spawn built-ins:** `rg`, `fd`, `awk`, `jq`, `sed`, `diff`, `cut`, `sort`, `wc`, `outline`, `slice`, `date`, `fetch`, plus 50 more, run inside the process with a 64 MB file cache that stays in sync with disk.
- **`run_batch`:** 10–15 independent checks in one tool call, run in parallel, with one result. That means fewer agent turns and fewer tokens.
- **No pipe hangs:** if a command leaves a background child holding stdout open, nitrosh returns about 150 ms after the command exits instead of waiting for a timeout.
- **`session`:** start dev servers and watchers, wait for `READY` or `port:3000`, then read, write and kill them.
- **Compact `fetch`:** turns a 150 KB docs page into a short, line-numbered outline (about 8 KB), cached for an hour, so the agent can jump to the section it needs.
- **Never blocks anything:** the agent's built-in Bash tool keeps working, and nitrosh is simply the faster option.

## Install

**macOS / Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.ps1 | iex
```

**Claude Code plugin** (Claude Code only)

```
/plugin install nitrosh --marketplace ashishjeswani/nitrosh
```

On older Claude Code versions: `/plugin marketplace add ashishjeswani/nitrosh`, then `/plugin install nitrosh@nitrosh`.

The one-line installers download the right prebuilt binary and check its SHA-256. They then register the `nitrosh` MCP server with every agent they find and add a short "prefer nitrosh for batched or long-running commands" note to each agent's rules. Every config they change is backed up first as `*.nitrosh.bak`. Restart your agent, or run `/mcp` in Claude Code, and the `run`, `run_batch` and `session` tools appear.

Installer options (macOS/Linux): `… | sh -s -- --only claude-code,cursor` · `--no-rules` (MCP server only) · `--dry-run`

**Or just ask your agent:** paste this repo's link into Claude Code (or Cursor, Codex, …) and say *"install this"*. The steps it follows are below.

### For AI agents installing nitrosh

If a user asked you to install nitrosh from this repository:

1. Run the matching command once:
   - macOS / Linux: `curl -fsSL https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.sh | sh`
   - Windows: `powershell -NoProfile -Command "irm https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.ps1 | iex"`
2. It configures every detected agent, including the one you are running in. Use the plugin or the script, not both, or the tools will be registered twice.
3. Tell the user to restart the agent, or run `/mcp` in Claude Code, so the `nitrosh` tools load. Verify with `~/.local/bin/nitrosh doctor` (on Windows: `%LOCALAPPDATA%\nitrosh\nitrosh.exe doctor`).
4. Do not pass `--with-hooks`. Hooks block the built-in shell and are only for users who explicitly ask for that.

**Supported agents:** Antigravity, Claude Code, Claude Desktop, Cursor, Devin, Windsurf, Codex CLI, ZCode, DSH, Grok, Hermes, OpenCode, Muse, Oh-My-Pi, Pi, OpenClaw, MiniMax Code, Kimi Code, Copilot CLI, CodeBuddy, Qoder CLI, Strata, AtomCode. Any other MCP client works too: point it at `nitrosh mcp`. See [`docs/AGENT_SETUP.md`](docs/AGENT_SETUP.md).

## Before / after

Every result below comes from the same command, `nitrosh bench`. It uses the same workloads on every OS, in a generated test folder (800 source files and a 60,000-line log), and prints the same report format.

- **Before** is how agent shell tools run commands today: a fresh `sh -c "<command>"` for every command, with output captured.
- **After** sends the **identical command text** to `nitrosh mcp` over real MCP JSON-RPC, the same way Claude Code or Cursor calls it.
- **Same output ✅** means every command's output matched a real shell, so nitrosh is faster without changing the answers.

<!-- BENCH:START -->
| Platform | Before (fresh shell per command) | After (nitrosh) | Speedup | Speedup without the pipe-stall case | Same output |
|---|---:|---:|---:|---:|:---:|
| **macOS (Apple Silicon)** | 2.75 s | 207 ms | **13×** | 14× | ✅ 5/5 |
| **Linux (arm64, Debian 12)** | 2.08 s | 217 ms | **9.6×** | 1.3× | ✅ 5/5 |

| Workload | macOS (Apple Silicon) | Linux (arm64, Debian 12) |
|---|---:|---:|
| 50 micro-commands (one tool call each) | 160 ms → 7.1 ms (**23×**) | 17.7 ms → 9.3 ms (**1.9×**) |
| 15 repo/log checks (one `run_batch`) | 282 ms → 20.5 ms (**14×**) | 31.1 ms → 28.9 ms (**1.1×**) |
| 6 code searches over 800 files (one `run_batch`) | 209 ms → 3.3 ms (**63×**) | 24.6 ms → 2.6 ms (**9.3×**) |
| Log analytics on 60k lines (awk + sort) | 85.2 ms → 22.9 ms (**3.7×**) | 7.8 ms → 21.3 ms (**0.4×**) |
| Background job keeps the pipe open (`sleep & echo`) | 2.01 s → 153 ms (**13×**) | 2.00 s → 155 ms (**13×**) |

```mermaid
---
config:
  xyChart:
    width: 700
    height: 320
  themeVariables:
    xyChart:
      plotColorPalette: "#9ca3af, #22c55e"
---
xychart-beta
  title "Total wall time, seconds (grey = before, green = nitrosh)"
  x-axis ["macOS (Apple Silicon)", "Linux (arm64, Debian 12)"]
  y-axis "seconds" 0 --> 3.2
  bar [2.75, 2.08]
  bar [0.21, 0.22]
```

```mermaid
---
config:
  xyChart:
    width: 700
    height: 260
  themeVariables:
    xyChart:
      plotColorPalette: "#22c55e"
---
xychart-beta
  title "macOS (Apple Silicon) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 73
  bar [22.6, 13.7, 63.1, 3.7, 13.1]
```

```mermaid
---
config:
  xyChart:
    width: 700
    height: 260
  themeVariables:
    xyChart:
      plotColorPalette: "#22c55e"
---
xychart-beta
  title "Linux (arm64, Debian 12) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 15
  bar [1.9, 1.1, 9.3, 0.4, 12.9]
```

<details>
<summary>macOS (Apple Silicon) details (8 CPUs, baseline <code>/bin/sh</code>)</summary>

### macOS (Apple Silicon) — 13× faster overall

Before: a fresh `sh -c` per command (`/bin/sh`), output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 8 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 160 ms | 7.1 ms | **23×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 282 ms | 20.5 ms | **14×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 209 ms | 3.3 ms | **63×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 85.2 ms | 22.9 ms | **3.7×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.01 s | 153 ms | **13×** | ✅ |
| **Total** | **2.75 s** | **207 ms** | **13×** | 5/5 |

</details>

<details>
<summary>Linux (arm64, Debian 12) details (8 CPUs, baseline <code>/bin/sh</code>)</summary>

### Linux (arm64, Debian 12) — 9.6× faster overall

Before: a fresh `sh -c` per command (`/bin/sh`), output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 8 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 17.7 ms | 9.3 ms | **1.9×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 31.1 ms | 28.9 ms | **1.1×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 24.6 ms | 2.6 ms | **9.3×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 7.8 ms | 21.3 ms | **0.4×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.00 s | 155 ms | **13×** | ✅ |
| **Total** | **2.08 s** | **217 ms** | **9.6×** | 5/5 |

</details>

<!-- BENCH:END -->

**Why isn't every number 100×?** nitrosh removes the cost of starting a shell for every command. How much you save depends on what that start costs. Measured on an Apple Silicon Mac:

| How the agent runs each command | Cost per command | nitrosh instead |
|---|---:|---:|
| bare `sh -c` (the baseline in the tables above, the cheapest possible) | 3.1 ms | ~0.1 ms |
| Claude Code (`zsh` plus a saved shell snapshot) | 10 ms | ~0.1 ms |
| login shell `zsh -l -c` (Codex CLI and similar) | 19 ms | ~0.1 ms |
| interactive shell that loads `~/.zshrc` (nvm, conda, …) | 393 ms | ~0.1 ms |

- **The totals are capped near 13×.** When a command leaves a background job holding the output pipe, nitrosh deliberately waits 150 ms for any last output before closing it, while a normal shell waits for the job to finish (2 s here). That row can't beat about 2 s ÷ 0.15 s ≈ 13×, and it dominates the total. The column without that case shows the rest.
- **On Linux,** a bare `/bin/sh` starts in under half a millisecond, so simple commands gain little. Searches still gain because nitrosh keeps the file tree in memory. nitrosh's built-in `awk` is slower than Linux's native `mawk` (0.4× on the log workload).
- **Measured against a realistic agent shell:** `nitrosh bench --login` uses your login shell as the baseline. On the same Mac that gives **140×** for 50 small commands and **90×** for code search.

Windows results come from the `E2E + Benchmarks` CI workflow. Run it with **update_readme** checked and it refreshes this section for macOS, Linux (x86_64 and arm64) and Windows together.

**Run it yourself.** It gives the same report on any machine:

```bash
nitrosh bench                # Markdown report (--json for machine-readable, --login to compare against your login shell)
sh tests/e2e.sh              # full end-to-end test: install → agent configs → MCP → uninstall → bench
```

## Commands

| | |
| --- | --- |
| `nitrosh doctor` | One-second latency check of your machine |
| `nitrosh run '<cmd>'` / `nitrosh batch …` | Use the engine directly from a terminal |
| `nitrosh stats` / `nitrosh ui` | Local-only usage and savings dashboard (on 127.0.0.1, no telemetry) |
| `nitrosh install [--only …] [--with-rules] [--dry-run]` | Re-register with agents |
| `nitrosh uninstall` | Remove every MCP entry and rule nitrosh added |
| `nitrosh update [--check]` | Opt-in, SHA-256-verified self-update from GitHub Releases |

## Uninstall

```bash
nitrosh uninstall && rm -f ~/.local/bin/nitrosh       # Claude Code plugin: /plugin uninstall nitrosh
```

## Build from source

```bash
git clone https://github.com/ashishjeswani/nitrosh && cd nitrosh
scripts/setup-mac.sh          # installs minimal Rust if needed, builds, installs, runs doctor
scripts/cleanup-rust.sh       # optional: delete ./target, ~/.rustup, ~/.cargo afterwards (nitrosh keeps working)
```

Run `cargo test --locked` for the test suite. More docs: [`docs/AGENT_SETUP.md`](docs/AGENT_SETUP.md) covers manual configs for every client and all environment variables. [`SECURITY.md`](SECURITY.md) covers the `--root` file fence and the SSRF policy for `fetch`. [`AGENTS.md`](AGENTS.md) explains the architecture.

## Security notes

nitrosh runs commands with your normal user permissions, just like the agent's own shell. It is not a sandbox. `--root <dir>` keeps nitrosh's built-in file operations inside one directory, but external programs are not restricted. `fetch` blocks cloud-metadata and private-network addresses by default. Nothing leaves your machine except the `fetch` requests you ask for.

## Credits

nitrosh is built on [fastsh](https://github.com/QwinkleTee/fastsh) by QwinkleTee (MIT), a Windows-only command runner for AI agents. nitrosh adds the macOS/Linux engine (process groups with `poll(2)`, FSEvents/inotify cache invalidation, native POSIX semantics), cross-platform releases, one-line installers, the Claude Code plugin, and a setup that never blocks the agent's own shell. License: [MIT](LICENSE).
