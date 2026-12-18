<div align="center">

# ⚡ nitrosh

### Make Claude Code (and every AI coding agent) run commands faster, while using fewer tokens.

[![CI](https://github.com/ashishjeswani/nitrosh/actions/workflows/ci.yml/badge.svg)](https://github.com/ashishjeswani/nitrosh/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ashishjeswani/nitrosh?color=22c55e)](https://github.com/ashishjeswani/nitrosh/releases)
![Platforms](https://img.shields.io/badge/macOS%20·%20Linux%20·%20Windows-supported-blue)
[![License: MIT](https://img.shields.io/badge/license-MIT-lightgrey)](LICENSE)

**One command to install. Nothing to configure. Never blocks your agent.**

</div>

---

## 🚀 Install in 10 seconds

**macOS / Linux**
```bash
curl -fsSL https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.sh | sh
```

**Windows (PowerShell)**
```powershell
irm https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.ps1 | iex
```

**Claude Code plugin**
```
/plugin install nitrosh --marketplace ashishjeswani/nitrosh
```

> 💬 **Even easier:** paste `https://github.com/ashishjeswani/nitrosh` into Claude Code, Cursor or Codex and say **"install this"**.

Then restart your agent (in Claude Code, run `/mcp`). That's it.

---

## ✨ What you get

| | |
|---|---|
| ⚡ **Faster commands** | Your agent's searches, checks and scripts run inside one always-on process instead of starting a new shell every time: **up to 60× faster**. |
| 🪙 **Fewer tokens** | 15 checks go out in **1 tool call** instead of 15. Web docs come back as a compact outline: a 667 KB docs page becomes **2.4 KB**. |
| 🧘 **No more hangs** | When a command leaves something running in the background, your agent gets its answer in **0.15 s** instead of waiting seconds or minutes. |
| 🔌 **Works everywhere** | Claude Code, Claude Desktop, Cursor, Codex, Windsurf and 18 more agents, on macOS, Linux and Windows. |
| 🛡️ **Safe by default** | Your agent's own shell keeps working. Configs are backed up first, `nitrosh uninstall` removes everything, and nothing is sent anywhere. |

---

## 📊 Before vs. after

The same commands, timed on each operating system: a normal shell per command (**before**) against nitrosh (**after**). Every answer is checked to be identical.

<!-- BENCH:START -->
| | Before | After nitrosh | Faster | Same results |
|---|---:|---:|:---:|:---:|
| **macOS (arm64)** | 3.75 s | 286 ms | **13×** | ✅ 5/5 |
| **Linux (arm64)** | 2.17 s | 243 ms | **9.0×** | ✅ 5/5 |
| **Linux (x86_64)** | 2.22 s | 247 ms | **9.0×** | ✅ 5/5 |
| **Windows (x86_64)** | 5.80 s | 326 ms | **18×** | ✅ 5/5 |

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
  title "Same work, total seconds (grey = before, green = with nitrosh)"
  x-axis ["macOS (arm64)", "Linux (arm64)", "Linux (x86_64)", "Windows (x86_64)"]
  y-axis "seconds" 0 --> 6.7
  bar [3.75, 2.17, 2.22, 5.80]
  bar [0.29, 0.24, 0.25, 0.33]
```

<details>
<summary><b>Per-workload results and charts</b></summary>


| Workload | macOS (arm64) | Linux (arm64) | Linux (x86_64) | Windows (x86_64) |
|---|---:|---:|---:|---:|
| 50 micro-commands (one tool call each) | 630 ms → 35.2 ms (**18×**) | 49.9 ms → 17.8 ms (**2.8×**) | 53.4 ms → 15.3 ms (**3.5×**) | 1.76 s → 47.6 ms (**37×**) |
| 15 repo/log checks (one `run_batch`) | 589 ms → 36.6 ms (**16×**) | 64.8 ms → 36.6 ms (**1.8×**) | 73.8 ms → 44.5 ms (**1.7×**) | 1.00 s → 60.1 ms (**17×**) |
| 6 code searches over 800 files (one `run_batch`) | 310 ms → 8.9 ms (**35×**) | 41.1 ms → 5.3 ms (**7.8×**) | 75.0 ms → 5.2 ms (**14×**) | 909 ms → 13.9 ms (**65×**) |
| Log analytics on 60k lines (awk + sort) | 168 ms → 42.0 ms (**4.0×**) | 13.9 ms → 30.4 ms (**0.5×**) | 11.6 ms → 30.2 ms (**0.4×**) | 71.3 ms → 45.5 ms (**1.6×**) |
| Background job keeps the pipe open (`sleep & echo`) | 2.05 s → 163 ms (**13×**) | 2.00 s → 153 ms (**13×**) | 2.00 s → 151 ms (**13×**) | 2.05 s → 159 ms (**13×**) |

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
  title "macOS (arm64) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 40
  bar [17.9, 16.1, 34.8, 4.0, 12.6]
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
  title "Linux (arm64) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 16
  bar [2.8, 1.8, 7.8, 0.5, 13.1]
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
  title "Linux (x86_64) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 17
  bar [3.5, 1.7, 14.4, 0.4, 13.2]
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
  title "Windows (x86_64) — speedup per workload (×)"
  x-axis ["micro x50", "15 checks", "6 searches", "log awk", "bg job"]
  y-axis "times faster" 0 --> 76
  bar [37.0, 16.7, 65.4, 1.6, 12.9]
```

<details>
<summary>macOS (arm64) details (3 CPUs, baseline <code>/bin/sh</code>)</summary>

### macOS (arm64) — 13× faster overall

Before: a fresh `/bin/sh -c` per command, output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 3 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 630 ms | 35.2 ms | **18×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 589 ms | 36.6 ms | **16×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 310 ms | 8.9 ms | **35×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 168 ms | 42.0 ms | **4.0×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.05 s | 163 ms | **13×** | ✅ |
| **Total** | **3.75 s** | **286 ms** | **13×** | 5/5 |

</details>

<details>
<summary>Linux (arm64) details (4 CPUs, baseline <code>/bin/sh</code>)</summary>

### Linux (arm64) — 9.0× faster overall

Before: a fresh `/bin/sh -c` per command, output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 4 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 49.9 ms | 17.8 ms | **2.8×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 64.8 ms | 36.6 ms | **1.8×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 41.1 ms | 5.3 ms | **7.8×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 13.9 ms | 30.4 ms | **0.5×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.00 s | 153 ms | **13×** | ✅ |
| **Total** | **2.17 s** | **243 ms** | **9.0×** | 5/5 |

</details>

<details>
<summary>Linux (x86_64) details (4 CPUs, baseline <code>/bin/sh</code>)</summary>

### Linux (x86_64) — 9.0× faster overall

Before: a fresh `/bin/sh -c` per command, output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 4 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 53.4 ms | 15.3 ms | **3.5×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 73.8 ms | 44.5 ms | **1.7×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 75.0 ms | 5.2 ms | **14×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 11.6 ms | 30.2 ms | **0.4×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.00 s | 151 ms | **13×** | ✅ |
| **Total** | **2.22 s** | **247 ms** | **9.0×** | 5/5 |

</details>

<details>
<summary>Windows (x86_64) details (4 CPUs, baseline <code>C:\Program Files\Git\usr\bin\sh.exe</code>)</summary>

### Windows (x86_64) — 18× faster overall

Before: a fresh `C:\Program Files\Git\usr\bin\sh.exe -c` per command, output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of 5 runs · 4 CPUs · nitrosh 0.1.0.

| Workload | Before | After | Speedup | Same output |
|---|---:|---:|---:|:---:|
| 50 micro-commands (one tool call each) | 1.76 s | 47.6 ms | **37×** | ✅ |
| 15 repo/log checks (one `run_batch`) | 1.00 s | 60.1 ms | **17×** | ✅ |
| 6 code searches over 800 files (one `run_batch`) | 909 ms | 13.9 ms | **65×** | ✅ |
| Log analytics on 60k lines (awk + sort) | 71.3 ms | 45.5 ms | **1.6×** | ✅ |
| Background job keeps the pipe open (`sleep & echo`) | 2.05 s | 159 ms | **13×** | ✅ |
| **Total** | **5.80 s** | **326 ms** | **18×** | 5/5 |

</details>

</details>

<!-- BENCH:END -->

<sub>Measured by <code>nitrosh bench</code> on GitHub's CI machines. Run it on your own machine to see your numbers.</sub>

---

## 🧰 Handy commands

```bash
nitrosh doctor        # 1-second health and speed check
nitrosh bench         # before/after benchmark on your machine
nitrosh stats         # how much time and how many tokens you've saved (stays on your machine)
nitrosh uninstall     # remove nitrosh from every agent
```

---

<details>
<summary><b>🤖 For AI agents installing nitrosh</b></summary>

If a user asked you to install nitrosh from this repository:

1. Run the matching command once:
   - macOS / Linux: `curl -fsSL https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.sh | sh`
   - Windows: `powershell -NoProfile -Command "irm https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.ps1 | iex"`
2. It configures every detected agent, including the one you are running in. Use the plugin or the script, not both, or the tools will be registered twice.
3. Tell the user to restart the agent, or run `/mcp` in Claude Code, so the `nitrosh` tools (`run`, `run_batch`, `session`) load. Verify with `~/.local/bin/nitrosh doctor` (on Windows: `%LOCALAPPDATA%\nitrosh\nitrosh.exe doctor`).
4. Do not pass `--with-hooks`. Hooks block the built-in shell and are only for users who explicitly ask for that.

</details>

<details>
<summary><b>🔌 Supported agents</b></summary>

Antigravity · Claude Code · Claude Desktop · Cursor · Devin · Windsurf · Codex CLI · ZCode · DSH · Grok · Hermes · OpenCode · Muse · Oh-My-Pi · Pi · OpenClaw · MiniMax Code · Kimi Code · Copilot CLI · CodeBuddy · Qoder CLI · Strata · AtomCode

Any other MCP client works too: point it at `nitrosh mcp`. Manual setup for each client is in [`docs/AGENT_SETUP.md`](docs/AGENT_SETUP.md).

</details>

<details>
<summary><b>⚙️ How it works</b></summary>

Agents normally run every command by starting a brand-new shell, waiting for it, and reading the output. nitrosh is an MCP server that stays running and gives the agent three tools:

- **`run`** runs a command. Common tools (`rg`, `fd`, `grep`, `awk`, `jq`, `sed`, `sort`, `wc`, `diff`, `fetch` and about 50 more) run inside nitrosh, using an in-memory file cache, so no new process is started.
- **`run_batch`** runs many independent commands in parallel in one tool call.
- **`session`** starts dev servers and watchers, waits until they're ready (for example `port:3000`), and lets the agent read, write to and stop them.

Installer options (macOS/Linux): `… | sh -s -- --only claude-code,cursor` · `--no-rules` (tools only, no usage note) · `--dry-run`

</details>

<details>
<summary><b>📐 Why isn't every number 100×?</b></summary>

nitrosh removes the cost of starting a shell, so the gain depends on what that start costs. Measured on an Apple Silicon Mac:

| How the agent runs each command | Cost per command | With nitrosh |
|---|---:|---:|
| bare `sh -c` (the baseline in the tables above, the cheapest possible) | 3.1 ms | ~0.1 ms |
| Claude Code (`zsh` plus a saved shell snapshot) | 10 ms | ~0.1 ms |
| login shell `zsh -l -c` (Codex CLI and similar) | 19 ms | ~0.1 ms |
| interactive shell that loads `~/.zshrc` | 393 ms | ~0.1 ms |

- **The totals are capped near 13×.** For a command that leaves a background job running, nitrosh waits 150 ms for any last output, while a normal shell waits for the job to finish (2 s in the test). That row can't beat about 13×, and it dominates the total.
- **On Linux,** a bare `/bin/sh` starts in under half a millisecond, so simple commands gain little. Searches and background jobs still gain a lot. nitrosh's built-in `awk` is slower than Linux's native `mawk`.
- **Against a realistic agent shell,** `nitrosh bench --login` gives **140×** for small commands and **90×** for code search on the same Mac.

</details>

<details>
<summary><b>🛠️ Build from source, tests, uninstall</b></summary>

```bash
git clone https://github.com/ashishjeswani/nitrosh && cd nitrosh
scripts/setup-mac.sh          # installs minimal Rust if needed, builds, installs, runs doctor
scripts/cleanup-rust.sh       # optional: delete the Rust toolchain and build files afterwards
cargo test --locked           # unit tests
sh tests/e2e.sh               # full end-to-end test: install → agent configs → MCP → uninstall → benchmark
```

To uninstall: `nitrosh uninstall && rm -f ~/.local/bin/nitrosh`. For the Claude Code plugin, run `/plugin uninstall nitrosh`.

</details>

<details>
<summary><b>🔒 Security</b></summary>

nitrosh runs commands with your normal user permissions, just like the agent's own shell. It is not a sandbox. `--root <dir>` keeps nitrosh's built-in file operations inside one folder. `fetch` blocks cloud-metadata and private-network addresses. Usage stats stay on your machine. Details: [`SECURITY.md`](SECURITY.md).

</details>

---

<div align="center">

Built on [fastsh](https://github.com/QwinkleTee/fastsh) by QwinkleTee (MIT): nitrosh adds macOS and Linux support, one-command installers and the Claude Code plugin.

**If nitrosh saves you time, give it a ⭐ so others can find it.**

</div>
