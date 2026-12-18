# AI Agent Setup Guide

`nitrosh install --with-rules` sets up the binary, MCP server configs, usage rules, `PreToolUse` enforcement hooks, and a Windows Start Menu shortcut in one step.

---

## 1. Auto-Install & Uninstall

```powershell
# Preview detected agents, config paths, and Start Menu shortcut without editing disk
.\nitrosh-windows-x86_64.exe install --dry-run

# Install to %LOCALAPPDATA%\nitrosh\nitrosh.exe, add Start Menu shortcut, patch MCP configs (.nitrosh.bak backups), and enable rules + hooks
.\nitrosh-windows-x86_64.exe install --with-rules

# Optional variants: rules without PreToolUse hooks, only specific agents, or built-ins fenced to one repo
.\nitrosh-windows-x86_64.exe install --with-rules --no-hooks
.\nitrosh-windows-x86_64.exe install --only claude-code,devin --with-rules
.\nitrosh-windows-x86_64.exe install --root C:\my\repo --with-rules
.\nitrosh-windows-x86_64.exe install --no-copy --with-rules          # keep current exe in place (auto-enabled for Scoop/winget)
.\nitrosh-windows-x86_64.exe install --binary C:\tools\nitrosh.exe    # register an explicit nitrosh binary path
```

Restart your client (or reload MCP servers), then run `nitrosh doctor`.

- **Enforced by `--with-rules`:** Writes task-based usage rules for Antigravity (`trigger: always_on`), Claude Code, Codex CLI, ZCode, DSH, Grok, Hermes (`SOUL.md`), OpenCode, Oh-My-Pi, Pi, OpenClaw (`workspace/AGENTS.md`), MiniMax Code, Kimi Code, Copilot CLI (`copilot-instructions.md`), CodeBuddy / WorkBuddy Code (`CODEBUDDY.md`), Qoder CLI, Strata (`data/agent/home/AGENTS.md`), and AtomCode (`ATOMCODE.md`), plus `PreToolUse` hooks/guards (`hooks.json`, `settings.json`, `.zcode/cli/config.json`, `nitrosh-guard.mjs` + `cordis.patch.yml` for DSH/Strata, or `extensions/nitrosh-guard.ts` for Oh-My-Pi/Pi) calling `nitrosh hook <antigravity|claude-code|zcode|atomcode>` (or in-process guards for DSH/Strata/Oh-My-Pi/Pi) to prevent accidental PowerShell/Bash fallbacks. Rules and hooks are installed only when `nitrosh` MCP is detected and configured for that host (`# allow-shell` guidance is emitted only when hooks are enabled), and hooks fail open (`ask` / `{}` / `{"action":"allow"}`) if `nitrosh` MCP is unconfigured, on missing binary, daemons, `NITROSH_DISABLE_HOOK=1`, or commands containing `# allow-shell`.
- **Explicit self-update:** Run `nitrosh update --check` to check for a newer GitHub release or `nitrosh update` to download, verify against `SHA256SUMS.txt`, and swap in place (never runs automatically; refuses dev/Scoop/winget-managed paths).
- **Clean uninstall:** Removes `nitrosh` MCP entries, installed rules, `nitrosh` hook entries, and the Start Menu shortcut (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\nitrosh.lnk`):
  ```powershell
  nitrosh uninstall
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue "$env:LOCALAPPDATA\nitrosh"
  ```

---

## 2. Universal Drop-In Agent Rule

Paste into rules/instructions for Cursor, Windsurf, Codex CLI, Claude Desktop, or Muse so the model uses `run_batch` and zero-spawn built-ins immediately:

```markdown
# Prefer `nitrosh` MCP for Local Commands, Parallel Batches & Web Docs

- Default to `nitrosh` MCP (`run`, `run_batch`, `session`) over PowerShell/Bash for searches, file counts, log/JSON inspection, multi-step checks, and web docs.
- Batch independent commands in `run_batch` with top-level `cwd` + `cmds: [...]` (or `jobs: [{id, cmd, after: ["prev"]}]` via `$OUT_prev` / `$FILE_prev`). Keep the default `8,800 B` cap unless you need more.
- Use zero-spawn built-ins instead of `python -c`: `rg` (`--counts`, `-N -I`), `fd -H --no-ignore -t f`, `fd ... | xargs wc -l | grep -v ' total$' | sort -rn`, `outline`, `slice a:1-80 b:20-90`, `awk`, `jq`, `sed`, `diff`, `stat`, `du`, `compact`.
- Keep payloads under context budgets: pass `compact: true` for builds/tests/logs/diffs, set explicit `max_output_bytes` (e.g. `4000`–`8000`) on large reads, and narrow reads with `outline --match`, `slice file:a-b`, or `rg --counts`.
- Read web pages in 2 steps: `fetch <url>` for the `L...` map (1-hour cache), then `--query`, `--section`, `--find`, or `--lines A-B` (< 10 ms; `--fresh` bypasses cache).
- Run servers/watchers via `session(action="start", cmd="...", wait_for="READY"|"port:3000")`, then `read`, `write`, `kill`.
- Subset POSIX parser (no `if`/`for`/`while`/`case` loops, shell functions, or PowerShell cmdlets like `Get-ChildItem`; built-in `ls` omits `total` header lines): use `run_batch` (`cmds`) instead of loops. If `nitrosh` returns `shell parse error` or `unsupported flag`, fall back immediately to the native shell or bypass a specific built-in with `NITROSH_NO_BUILTIN=<tool>`.
```

---

## 3. Manual Config Locations

Print `<NITROSH_EXE>` first (`$env:LOCALAPPDATA\nitrosh\nitrosh.exe` — clients do not expand `%LOCALAPPDATA%` inside JSON/TOML):

| Client | MCP Config | Rule Placement |
| --- | --- | --- |
| **Antigravity** | `%USERPROFILE%\.gemini\config\mcp_config.json` *(primary; also updates legacy `.gemini\antigravity\mcp_config.json` when present, sets eager tool flags)* | `%USERPROFILE%\.gemini\config\rules\nitrosh.md` + `%USERPROFILE%\.gemini\config\skills\nitrosh\SKILL.md` |
| **Claude Code** | `%USERPROFILE%\.claude.json` (`claude mcp add nitrosh -- "<NITROSH_EXE>" mcp`) | `%USERPROFILE%\.claude\rules\nitrosh.md` or `CLAUDE.md` (`CLAUDE_CONFIG_DIR` moves all of these) |
| **Claude Desktop** | `%APPDATA%\Claude\claude_desktop_config.json` | Project / Custom Instructions |
| **Cursor** | `%USERPROFILE%\.cursor\mcp.json` or `.cursor/mcp.json` | `.cursor/rules/nitrosh.mdc` or `AGENTS.md` |
| **Devin** | `%APPDATA%\devin\mcp_config.json` *(Desktop & Devin - Next)* | Project / Custom Instructions |
| **Windsurf** | `%USERPROFILE%\.codeium\windsurf\mcp_config.json` | `.windsurfrules` or `AGENTS.md` |
| **Codex CLI** | `%USERPROFILE%\.codex\config.toml` *(TOML below)* | `%USERPROFILE%\.codex\AGENTS.md` *(written by `--with-rules`)* or workspace `AGENTS.md` |
| **ZCode** | `%USERPROFILE%\.zcode\cli\config.json` *(ZCode JSON below)* | `%USERPROFILE%\.zcode\AGENTS.md` |
| **DSH** | `%USERPROFILE%\.dsh\profiles\{web,tui,headless}\cordis.patch.yml` *(Cordis YAML below)* | `%USERPROFILE%\.dsh\AGENTS.md` |
| **Grok** | `%USERPROFILE%\.grok\config.toml` *(TOML below)* | `%USERPROFILE%\.grok\AGENTS.md` |
| **Hermes** | `%HERMES_HOME%\config.yaml` *(default `%LOCALAPPDATA%\hermes\config.yaml`; YAML below)* | `%HERMES_HOME%\SOUL.md` |
| **OpenCode** | `%XDG_CONFIG_HOME%\opencode\opencode.json` or `opencode.jsonc` *(default `%USERPROFILE%\.config\opencode\...`; JSON below)* | `%XDG_CONFIG_HOME%\opencode\AGENTS.md` |
| **Muse** | `%XDG_CONFIG_HOME%\muse\settings.json` *(default `%USERPROFILE%\.config\muse\settings.json`; typed `stdio` + `schema_version: 1`)* | Project / Custom Instructions |
| **Oh-My-Pi** | `%USERPROFILE%\.omp\agent\mcp.json` *(or `profiles\<OMP_PROFILE>\agent\mcp.json`; typed `stdio` JSON shape)* | `%USERPROFILE%\.omp\agent\AGENTS.md` |
| **Pi** | `%PI_CODING_AGENT_DIR%\mcp.json` *(default `%USERPROFILE%\.pi\agent\mcp.json`; standard JSON shape below)* | `%PI_CODING_AGENT_DIR%\AGENTS.md` |
| **OpenClaw** | `%OPENCLAW_CONFIG_PATH%`, else `%OPENCLAW_STATE_DIR%\openclaw.json` *(default `%USERPROFILE%\.openclaw\openclaw.json`, or `.openclaw-<OPENCLAW_PROFILE>` for a named profile; nested `mcp.servers` JSON below; install clears `"enabled": false`)* | `%OPENCLAW_WORKSPACE_DIR%\AGENTS.md`, else `<state dir>\workspace\AGENTS.md` *(written only when the workspace exists; a custom `agents.defaults.workspace` in `openclaw.json` is not followed)* |
| **MiniMax Code** | `%MINIMAX_DATA_DIR%\mcp.json` *(else `%MAVIS_DATA_DIR%`, else `%USERPROFILE%\.minimax-<MINIMAX_PROFILE>` for a named profile, default `%USERPROFILE%\.minimax\mcp.json`; standard JSON shape below)* | `<data dir>\AGENTS.md` |
| **Kimi Code** | `%KIMI_CODE_HOME%\mcp.json` *(default `%USERPROFILE%\.kimi-code\mcp.json`; standard JSON shape below)* | `%KIMI_CODE_HOME%\AGENTS.md` |
| **Copilot CLI** | `%COPILOT_HOME%\mcp-config.json` *(default `%USERPROFILE%\.copilot\mcp-config.json`; Copilot local JSON below)* | `%COPILOT_HOME%\copilot-instructions.md` |
| **CodeBuddy** *(incl. WorkBuddy Code)* | `%CODEBUDDY_CONFIG_DIR%\.mcp.json` *(default `%USERPROFILE%\.codebuddy\.mcp.json`; an existing deprecated `mcp.json` is updated in place when `.mcp.json` is absent, so it is never shadowed; standard JSON shape below)* | `%CODEBUDDY_CONFIG_DIR%\CODEBUDDY.md` |
| **Qoder CLI** | `%QODER_CONFIG_DIR%\settings.json` *(default `%USERPROFILE%\.qoder\settings.json`; standard JSON shape below)* | `%QODER_CONFIG_DIR%\AGENTS.md` |
| **Strata** | `%STRATA_HOME%\data\agent\home\profiles\web\cordis.patch.yml` *(default `%USERPROFILE%\.strata\...`; embedded DSH `web` profile, Cordis YAML below)* | `%STRATA_HOME%\data\agent\home\AGENTS.md` |
| **AtomCode** | `%ATOMCODE_HOME%\mcp.json` *(default `%USERPROFILE%\.atomcode\mcp.json`; standard JSON shape below; map-based `PreToolUse` hook written to `hooks.json`)* | `%ATOMCODE_HOME%\ATOMCODE.md` |

Standard JSON clients (`Antigravity`, `Claude Code`, `Claude Desktop`, `Cursor`, `Devin`, `Windsurf`, `Pi`, `MiniMax Code`, `Kimi Code`, `CodeBuddy`, `Qoder CLI`, `AtomCode`; add `"--root", "C:\\my\\repo"` to `args` to fence built-ins):

```json
{
  "mcpServers": {
    "nitrosh": { "command": "<NITROSH_EXE>", "args": ["mcp"] }
  }
}
```

**AtomCode on Windows.** Run `nitrosh install --only atomcode --with-rules` again to upgrade an older hook. The installer uses Windows PowerShell for executable paths with spaces or special characters. To verify enforcement, run `atomcode hooks test PreToolUse` and check the hook's status and JSON output. AtomCode 5.2.10 can exit successfully even when the hook fails to start.

The installer preserves a user-defined `hooks.nitrosh-enforce` and reports the conflict. If `mcpServers.nitrosh.disabled` is `true`, installation skips the AtomCode configuration, rules and hooks. An existing nitrosh hook lets bash through while MCP is disabled.

Oh-My-Pi (`%USERPROFILE%\.omp\agent\mcp.json`):

```json
{
  "mcpServers": {
    "nitrosh": { "type": "stdio", "command": "<NITROSH_EXE>", "args": ["mcp"], "enabled": true }
  }
}
```

Copilot CLI (`%COPILOT_HOME%\mcp-config.json`; `tools` defaults to `["*"]`, and an existing custom `tools` allowlist is kept on re-install):

```json
{
  "mcpServers": {
    "nitrosh": { "type": "local", "command": "<NITROSH_EXE>", "args": ["mcp"], "tools": ["*"] }
  }
}
```

OpenClaw (`%OPENCLAW_CONFIG_PATH%` or `%OPENCLAW_STATE_DIR%\openclaw.json`; JSONC comments and trailing commas are preserved, while configs using unquoted keys or single-quoted strings are reported as invalid and left untouched):

```json
{
  "mcp": {
    "servers": {
      "nitrosh": { "command": "<NITROSH_EXE>", "args": ["mcp"] }
    }
  }
}
```

Muse (`%XDG_CONFIG_HOME%\muse\settings.json`):

```json
{
  "schema_version": 1,
  "mcpServers": {
    "nitrosh": { "type": "stdio", "command": "<NITROSH_EXE>", "args": ["mcp"], "enabled": true }
  }
}
```

OpenCode (`%XDG_CONFIG_HOME%\opencode\opencode.json` / `opencode.jsonc`):

```json
{
  "mcp": {
    "servers": {
      "nitrosh": { "type": "local", "command": ["<NITROSH_EXE>", "mcp"] }
    }
  }
}
```

Codex CLI (`~/.codex/config.toml`) & Grok (`~/.grok/config.toml`):

```toml
[mcp_servers.nitrosh]
command = '<NITROSH_EXE>'
args = ['mcp']
```

Hermes (`%HERMES_HOME%\config.yaml`):

```yaml
mcp_servers:
  nitrosh:
    command: '<NITROSH_EXE>'
    args: ['mcp']
```

ZCode (`~/.zcode/cli/config.json`):

```json
{
  "mcp": {
    "servers": {
      "nitrosh": { "type": "stdio", "command": "<NITROSH_EXE>", "args": ["mcp"], "enabled": true }
    }
  }
}
```

DSH (`~/.dsh/profiles/web/cordis.patch.yml`) & Strata (`%STRATA_HOME%\data\agent\home\profiles\web\cordis.patch.yml`):

```yaml
- insert:
    - id: mcp-nitrosh
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: nitrosh
        transport: stdio
        command: '<NITROSH_EXE>'
        args:
          - 'mcp'
```

---

## 4. Environment Overrides

| Env Var | Purpose | Example |
| --- | --- | --- |
| `NITROSH_ROOT` | Workspace root fence for built-in FS ops + `cwd` (same as `--root`; not an OS sandbox) | `C:\my\repo` |
| `NITROSH_NO_BUILTIN` | Bypass named built-ins (`awk,jq`) or all (`1`/`*`) to external `PATH` binaries | `awk,jq` |
| `NITROSH_MAX_OUTPUT_BYTES` | Override caps (`16384` `run` / `8800` `run_batch`, `0` disables) | `12000` |
| `NITROSH_FALLBACK_ENCODING` | Fallback encoding for non-UTF-8 files (`rg` / `iconv`, e.g. `cp932`, `utf-16le`) | `cp932` |
| `NITROSH_NO_CACHE` | Disable the 64 MB RAM workspace cache (`1`/`true`/`yes`) | `1` |
| `NITROSH_QUIET` | Suppress interactive CLI `nitrosh run` timing footnote on stderr (`1`/`true`/`yes`; pipes/redirects are always clean) | `1` |
| `NITROSH_NO_METRICS` | Disable `%LOCALAPPDATA%\nitrosh\metrics.jsonl` recording (any value except `0`/`false`/`no`/`off`) | `1` |
| `NITROSH_METRICS_PATH` | Override local telemetry ledger path | `C:\path\to\metrics.jsonl` |
| `NITROSH_LOCALES_DIR` | Override custom `nitrosh ui` JSON locale pack directory (default `%LOCALAPPDATA%\nitrosh\locales`) | `C:\path\to\locales` |
| `NITROSH_NO_DOUBLE_CLICK_UI` | Disable 0-arg Explorer double-click `nitrosh ui` launch (`1`/`true`/`yes`/`on`) | `1` |
| `NITROSH_DISABLE_HOOK` | Bypass `nitrosh hook` / guard enforcement (any value except `0`/`false`/`no`/`off`; or use `# allow-shell`) | `1` |
| `NITROSH_SSRF_ALLOW_CIDRS` | Comma-separated IPv4/IPv6 CIDRs explicitly permitted on direct `fetch` (for corporate intranets; never bypasses `Strict` cross-origin redirects or `websearch --fetch`) | `10.20.0.0/16` |
| `CODEX_HOME` | Override Codex CLI config & `AGENTS.md` directory (supports `~`; default `%USERPROFILE%\.codex`) | `~/.codex` |
| `CLAUDE_CONFIG_DIR` | Override Claude Code config directory for `.claude.json`, `rules\nitrosh.md`, and `settings.json` (supports `~`; default `.claude.json` in `%USERPROFILE%`, rules & settings in `%USERPROFILE%\.claude`) | `D:\claude-config` |
| `HERMES_HOME` | Override Hermes agent config directory (supports `~`; default `%LOCALAPPDATA%\hermes`) | `~/.hermes` |
| `XDG_CONFIG_HOME` | Override XDG config root for OpenCode & Muse (supports `~`; default `%USERPROFILE%\.config`) | `~/.config` |
| `PI_CODING_AGENT_DIR` | Override Pi agent config directory (supports `~`; default `%USERPROFILE%\.pi\agent`) | `~/.pi/agent` |
| `PI_CONFIG_DIR` / `OMP_PROFILE` | Override Oh-My-Pi root dir name (default `.omp`) and active profile (`~/.omp/profiles/<name>/agent`) | `work` |
| `OPENCLAW_STATE_DIR` / `OPENCLAW_HOME` / `OPENCLAW_PROFILE` | OpenClaw state directory: `OPENCLAW_STATE_DIR` wins; otherwise `<OPENCLAW_HOME or %USERPROFILE%>\.openclaw[-<profile>]` (supports `~`) | `~/.openclaw` |
| `OPENCLAW_CONFIG_PATH` / `OPENCLAW_WORKSPACE_DIR` | Override the OpenClaw config file and the workspace holding `AGENTS.md` (config path supports `~`; workspace is used verbatim, like OpenClaw) | `~/.openclaw/openclaw.json` |
| `MINIMAX_DATA_DIR` / `MAVIS_DATA_DIR` / `MINIMAX_PROFILE` | MiniMax Code data directory: `MINIMAX_DATA_DIR` > `MAVIS_DATA_DIR` > `%USERPROFILE%\.minimax-<profile>` > `%USERPROFILE%\.minimax` (supports `~`) | `~/.minimax` |
| `KIMI_CODE_HOME` | Override Kimi Code config & `AGENTS.md` directory (supports `~`; default `%USERPROFILE%\.kimi-code`) | `~/.kimi-code` |
| `COPILOT_HOME` | Override Copilot CLI config & instructions directory (supports `~`; default `%USERPROFILE%\.copilot`) | `~/.copilot` |
| `CODEBUDDY_CONFIG_DIR` | Override CodeBuddy config directory (supports `~`; default `%USERPROFILE%\.codebuddy`) | `~/.codebuddy` |
| `QODER_CONFIG_DIR` | Override Qoder CLI config directory (supports `~`; default `%USERPROFILE%\.qoder`) | `~/.qoder` |
| `STRATA_HOME` | Override Strata data root for embedded DSH config & `AGENTS.md` (supports `~`; default `%USERPROFILE%\.strata`) | `~/.strata` |
| `ATOMCODE_HOME` | Override AtomCode config, `ATOMCODE.md`, and `hooks.json` directory (supports `~`; default `%USERPROFILE%\.atomcode`) | `~/.atomcode` |
| `BRAVE_API_KEY` / `TAVILY_API_KEY` / `EXA_API_KEY` / `SEARXNG_URL` / `KEENABLE_API_KEY` | Enable `websearch` (first configured wins, in that order; Keenable is last) | `your-api-key` |
| `KEENABLE_KEYLESS` | Explicit opt-in (`1`/`true`) for Keenable's keyless `/v1/search/public` when no key above is set (never a fallback; default Keenable data policy logs queries/results: <https://docs.keenable.ai/data-privacy>) | `1` |

---

## 5. Security Boundaries (`--root`, `fetch` SSRF Policy & Opt-Outs)

1. **`--root` / `NITROSH_ROOT` is a built-in FS fence + `cwd` guardrail, NOT an OS sandbox:**
   - Covers `nitrosh` built-in reads, writes, unlinks, shell redirects, globs, recursive `cp`/`rm`, `fetch -o`, and `cwd` (canonicalizing symlinks and NTFS junctions eagerly).
   - External binaries (`git`, `cargo`, `node`, `python`, `powershell`, etc.) still execute under your normal Windows user token with normal process and network access. Do not expose `nitrosh mcp` to untrusted prompts or repositories without OS-level isolation (VM, container, or Windows Sandbox).
2. **`fetch` SSRF policy (`LoopbackOnly` vs `Strict`):**
   - **Direct `fetch` (initial hop):** Uses route-first proxy/WinINET resolution (`HTTPS_PROXY`/`HTTP_PROXY`/`NO_PROXY` + Windows WinINET system proxy) and enforces `LoopbackOnly` (`127.0.0.1`, `localhost`, `[::1]`) plus explicit `NITROSH_SSRF_ALLOW_CIDRS` entries while blocking cloud IMDS (`169.254.169.254`), RFC1918 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), CGNAT (`100.64.0.0/10`), link-local, multicast/reserved IPv4 & IPv6 (`::ffff:0:0/96`, NAT64, Teredo, 6to4, ULA, site-local, `2001:2::/48`), `.local`/`.internal`/`metadata*` hostnames, and DNS failures (fail-closed in `SsrfSafeResolver`).
   - **Cross-origin redirects & `websearch --fetch`:** Enforce `Strict` mode, blocking loopback (`127.0.0.1`, `localhost`, `[::1]`) as well as all private/IMDS/reserved ranges above.
3. **Built-in opt-outs (`NITROSH_NO_BUILTIN`):**
   - Set `NITROSH_NO_BUILTIN=awk,jq` (comma-separated) or `NITROSH_NO_BUILTIN=1` / `*` to bypass built-in interception and run external `PATH` executables directly when a command requires full GNU/external behavior.
