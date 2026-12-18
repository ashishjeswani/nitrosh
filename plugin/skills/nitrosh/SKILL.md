---
name: nitrosh
description: Use the nitrosh MCP tools (run, run_batch, session) for fast local searches, file/log/JSON inspection, multi-step checks, git/build/test runs, background servers and web docs. Prefer them over spawning a new shell when several independent commands can be batched.
---

# Using nitrosh

nitrosh is a long-running shell, so commands skip process startup. Many common tools run inside it as built-ins (`rg`, `fd`, `awk`, `jq`, `sed`, `diff`, `cut`, `sort`, `wc`, `outline`, `slice`, `fetch`). It never replaces or blocks the built-in Bash tool, so use whichever fits.

- **Batch independent commands** in one `run_batch` call with `cwd` and `cmds: [...]`. For dependent steps, use `jobs: [{id, cmd, after: ["prev"]}]` and reference earlier output with `$OUT_prev` / `$FILE_prev`.
- **Search and read cheaply:**
  - `rg --counts -F -e a -e b` for match counts.
  - `fd -e py . | xargs wc -l | sort -rn` for file sizes.
  - `outline --match 'fn name' src` to list definitions.
  - `slice file:40-120` to read a line range.
- **Large output:** pass `compact: true` for builds, tests and logs, or set `max_output_bytes`.
- **Web docs:** `fetch <url>` returns a line-numbered map. Then drill in with `--query`, `--section`, `--find` or `--lines A-B` (cached for 1 hour).
- **Servers and watchers:** `session(action="start", cmd=..., wait_for="READY" | "port:3000")`, then `read`, `write` and `kill`.
- **Shell syntax:** the parser handles POSIX command syntax but not `if`/`for`/`while` loops or functions. Use `run_batch` instead of loops. If nitrosh reports `shell parse error` or `unsupported flag`, use the normal Bash tool for that command.
