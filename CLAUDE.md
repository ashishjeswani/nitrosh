# CLAUDE.md

Guidance for **Claude Code** and **Claude Desktop** when using `nitrosh` or editing this repo.

- **Batch parallel checks into one `run_batch` call** (`cwd` + `cmds`, default `8,800 B` cap, or `jobs` DAG via `$OUT_<id>` / `$FILE_<id>`).
- **Use zero-spawn built-ins instead of `python -c`:** `rg --counts`, `rg -N -I`, `fd -H --no-ignore -t f`, `fd -e py . | xargs wc -l | grep -v ' total$' | sort -rn` (filter `total` chunk lines), `outline`, `slice file:A-B`, `awk`, `jq`, `sed`, `diff`, `compact`.
- **Read web docs in 2 steps:** `fetch <url>` for the `L...` structural map (1-hour cache), then `--query`, `--section`, `--find`, or `--lines A-B` (< 10 ms; `--fresh` bypasses cache).
- **Use `session`** (`start` / `read` / `write` / `kill`) for background servers and watchers.

For module architecture, invariants, and security boundaries, see [`AGENTS.md`](AGENTS.md). Verify changes locally with:

```bash
cargo test --locked
cargo build --release --locked
./target/release/nitrosh doctor
```

Platform runners: `src/runner_win.rs` (Windows Job Objects + IOCP) and `src/runner_unix.rs` (process groups + poll); both expose the same API. Windows-only test fixtures are `#[cfg(windows)]`.
