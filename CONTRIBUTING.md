# Contributing to `nitrosh`

Requires stable Rust (`rustup`, `cargo`) on macOS, Linux or Windows 10/11. CI runs the tests on all three; releases are built by `.github/workflows/release.yml` when a `v*` tag is pushed.

## Development Loop

```bash
cargo test --locked
cargo build --release --locked
./target/release/nitrosh doctor          # Windows: .\target\release\nitrosh.exe doctor
```

## Guidelines

1. **Preserve the 3-tool MCP schema:** `nitrosh mcp` exposes strictly `run`, `run_batch`, and `session` with `0` `anyOf` and `0` `oneOf` fields (`mcp_schema_has_zero_anyof_and_keeps_three_tools` must pass). Add new utilities as built-ins, not new MCP tools.
2. **Preserve `--root` & SSRF safety:** Route built-in file operations through `ctx.resolve_path`, call `workspace_cache::global().invalidate_file_mutation` on writes/deletes, and preserve `validate_url_ssrf`.
3. **Keep dependencies minimal:** Avoid adding crates when pure Rust or `windows-sys` suffices, and avoid non-standard native build toolchains.
4. **Test edge cases:** Cover UTF-8 boundaries, Windows path normalization (`/c/...`, `\\?\`, spaces), `--root` symlink/junction escapes, and strict byte caps without personal paths or secrets.

Before opening a PR, confirm `cargo test --locked`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release --locked`, and doc updates (`README.md`, `AGENTS.md`, `llms.txt`) are clean.
