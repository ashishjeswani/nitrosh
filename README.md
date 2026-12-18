# ⚡ nitrosh

**Your AI coding agent's shell tool calls, 25–80× faster.** nitrosh is one small binary that runs as an MCP server for Claude Code, Claude Desktop, Cursor, Codex CLI, Windsurf, OpenCode and 15+ other agents, on macOS, Linux and Windows.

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

## Benchmarks (Apple Silicon Mac, release build)

| Workload | A fresh `zsh -c` per command | nitrosh | Speedup |
| --- | ---: | ---: | ---: |
| 50 small commands (`echo`, `pwd`, `test`, `date`, `$(( ))`, …) | 194 ms | 7.4 ms over 50 MCP calls · 2.5 ms in one `run_batch` | **26× · 77×** |
| Command whose background child keeps the pipe open (`sleep 5 &`) | 5,014 ms | 171 ms | **29×** |
| 6 repo-wide pattern searches | 193 ms (`grep -r`) | 7.8 ms (`run_batch` + built-in `rg`) | **25×** |

These numbers compare against a bare `zsh -c`. Agent shell tools usually do more per call (Claude Code sources a shell snapshot first), so real savings tend to be larger. Run `nitrosh doctor` to measure your own machine.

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
