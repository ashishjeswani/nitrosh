//! `nitrosh bench`: the same before/after workloads, measured the same way, on every OS.
//!
//! - **Before** = how agent shell tools run commands today: a fresh `sh -c "<cmd>"` per command
//!   with stdout/stderr captured, waiting for pipe EOF (`/bin/sh` on macOS/Linux, Git for
//!   Windows' `sh.exe` on Windows — Claude Code on Windows also runs through Git Bash).
//! - **After** = the identical command text sent to a live `nitrosh mcp` server over real
//!   JSON-RPC stdio, exactly as an agent calls it (`run` per command, or one `run_batch`).
//! - Every workload runs in a generated, deterministic fixture (800 source files + a 60k-line
//!   log), so numbers are comparable across machines, and each command's stdout is compared
//!   between before and after (whitespace-normalized) to prove nitrosh returns the same answer.
//!
//! Output is a Markdown report (default) or JSON (`--json`); `--render a.json b.json ...` merges
//! per-OS JSON results into one README-ready section with tables and Mermaid charts.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const BG_SLEEP_SECS: u32 = 2;

#[derive(Clone, Copy, PartialEq)]
enum AfterMode {
    /// One MCP `run` call per command (sequential, like an agent without batching).
    Sequential,
    /// All commands in one MCP `run_batch` call.
    Batch,
}

struct Workload {
    id: &'static str,
    title: &'static str,
    cmds: Vec<String>,
    after: AfterMode,
    runs_override: Option<usize>,
}

fn workloads() -> Vec<Workload> {
    let micro_base = [
        "echo ok",
        "basename \"$(pwd)\"",
        "basename src/mod_1/file_1.rs",
        "dirname src/mod_1/file_1.rs",
        "test -d src",
        "true",
        "printf '%s\\n' hello",
        "echo $((7 * 6))",
        "echo a b c | wc -w",
        "date +%Y",
    ];
    let micro: Vec<String> = (0..5).flat_map(|_| micro_base.iter().map(|s| s.to_string())).collect();

    let checks = [
        "grep -rl needle src | wc -l",
        "grep -rc 'fn ' src | wc -l",
        "ls src | wc -l",
        "wc -l < app.log",
        "head -n 3 app.log",
        "tail -n 2 app.log",
        "grep -c ERROR app.log",
        "cut -d' ' -f2 app.log | sort | uniq -c | sort -rn",
        "basename src/mod_7/file_12.rs",
        "cat src/mod_1/file_1.rs | wc -l",
        "sort -u words.txt | wc -l",
        "tr a-z A-Z < words.txt | head -n 2",
        "sed -n '5,7p' app.log",
        "awk 'END { print NR }' app.log",
        "echo $((40 + 2))",
    ];

    let search: Vec<String> = ["needle", "fn ", "struct ", "impl ", "TODO", "println"]
        .iter()
        .map(|p| format!("grep -rc '{p}' src | awk -F: '{{ s += $2 }} END {{ print s }}'"))
        .collect();

    vec![
        Workload {
            id: "micro",
            title: "50 micro-commands (one tool call each)",
            cmds: micro,
            after: AfterMode::Sequential,
            runs_override: None,
        },
        Workload {
            id: "batch",
            title: "15 repo/log checks (one `run_batch`)",
            cmds: checks.iter().map(|s| s.to_string()).collect(),
            after: AfterMode::Batch,
            runs_override: None,
        },
        Workload {
            id: "search",
            title: "6 code searches over 800 files (one `run_batch`)",
            cmds: search,
            after: AfterMode::Batch,
            runs_override: None,
        },
        Workload {
            id: "logs",
            title: "Log analytics on 60k lines (awk + sort)",
            cmds: vec!["awk '{ c[$2]++ } END { for (k in c) print k, c[k] }' app.log | sort".to_string()],
            after: AfterMode::Sequential,
            runs_override: None,
        },
        Workload {
            id: "bgjob",
            title: "Background job keeps the pipe open (`sleep & echo`)",
            cmds: vec![format!("sleep {BG_SLEEP_SECS} & echo started")],
            after: AfterMode::Sequential,
            runs_override: Some(1),
        },
    ]
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WorkloadResult {
    pub id: String,
    pub title: String,
    pub commands: usize,
    pub before_ms: f64,
    pub after_ms: f64,
    pub speedup: f64,
    pub identical: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mismatches: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BenchReport {
    pub nitrosh: String,
    pub os: String,
    pub os_label: String,
    pub arch: String,
    pub cpus: usize,
    pub shell: String,
    #[serde(default)]
    pub login: bool,
    pub runs: usize,
    pub server_start_ms: f64,
    pub workloads: Vec<WorkloadResult>,
    pub total_before_ms: f64,
    pub total_after_ms: f64,
    pub speedup: f64,
    #[serde(default)]
    pub label: Option<String>,
}

pub struct BenchOptions {
    pub runs: usize,
    pub json: bool,
    pub shell: Option<String>,
    pub out_dir: Option<PathBuf>,
    pub label: Option<String>,
    /// Baseline is the user's login shell (`$SHELL -l -c`), as agents like Codex CLI run it.
    pub login: bool,
}

// ---------------------------------------------------------------------------
// Fixture
// ---------------------------------------------------------------------------

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

fn build_fixture(dir: &Path) -> std::io::Result<()> {
    let mut rng = Lcg(42);
    let src = dir.join("src");
    for m in 0..20 {
        let md = src.join(format!("mod_{m}"));
        std::fs::create_dir_all(&md)?;
        for f in 0..40 {
            let mut body = String::new();
            for l in 0..60 {
                let n = rng.next() % 1000;
                let line = match rng.next() % 8 {
                    0 => format!("fn func_{m}_{f}_{l}() {{\n"),
                    1 => format!("    let value_{l} = {n};\n"),
                    2 => format!("    // TODO: revisit {n}\n"),
                    3 => format!("struct Item{n};\n"),
                    4 => format!("impl Item{n} {{}}\n"),
                    5 => format!("    println!(\"{n}\");\n"),
                    6 if n % 17 == 0 => format!("    let needle = {n};\n"),
                    _ => "}\n".to_string(),
                };
                body.push_str(&line);
            }
            std::fs::write(md.join(format!("file_{f}.rs")), body)?;
        }
    }
    let levels = ["INFO", "INFO", "INFO", "DEBUG", "WARN", "ERROR"];
    let mut log = String::with_capacity(60_000 * 64);
    for i in 0..60_000u64 {
        let lvl = levels[(rng.next() % levels.len() as u64) as usize];
        log.push_str(&format!(
            "2026-01-01T{:02}:{:02}:{:02} {lvl} service_{} request {i} took {}ms\n",
            (i / 3600) % 24,
            (i / 60) % 60,
            i % 60,
            rng.next() % 12,
            rng.next() % 900
        ));
    }
    std::fs::write(dir.join("app.log"), log)?;
    let mut words = String::new();
    for _ in 0..5_000 {
        let len = 3 + rng.next() % 6;
        let w: String = (0..len).map(|_| (b'a' + (rng.next() % 26) as u8) as char).collect();
        words.push_str(&w);
        words.push('\n');
    }
    std::fs::write(dir.join("words.txt"), words)
}

// ---------------------------------------------------------------------------
// Baseline shell
// ---------------------------------------------------------------------------

fn resolve_shell(explicit: Option<&str>, login: bool) -> Result<PathBuf, String> {
    if login && explicit.is_none() && !cfg!(windows) {
        if let Some(sh) = std::env::var_os("SHELL").filter(|s| !s.is_empty()) {
            return Ok(PathBuf::from(sh));
        }
    }
    if let Some(s) = explicit.map(str::to_string).or_else(|| std::env::var("NITROSH_BENCH_SHELL").ok()) {
        let p = PathBuf::from(&s);
        return if p.is_file() { Ok(p) } else { which::which(&s).map_err(|_| format!("shell not found: {s}")) };
    }
    if cfg!(windows) {
        let mut cands: Vec<PathBuf> = Vec::new();
        for base in [std::env::var("ProgramFiles").ok(), std::env::var("ProgramW6432").ok()].into_iter().flatten() {
            cands.push(PathBuf::from(&base).join("Git").join("bin").join("sh.exe"));
            cands.push(PathBuf::from(&base).join("Git").join("usr").join("bin").join("sh.exe"));
        }
        if let Ok(p) = which::which("sh") {
            // Never pick WSL / System32 shims.
            if !p.to_string_lossy().to_ascii_lowercase().contains("system32") {
                cands.insert(0, p);
            }
        }
        cands
            .into_iter()
            .find(|p| p.is_file())
            .ok_or_else(|| "no POSIX `sh` found (install Git for Windows, or pass --shell)".to_string())
    } else {
        Ok(PathBuf::from("/bin/sh"))
    }
}

fn baseline_run(shell: &Path, login: bool, cwd: &Path, cmd: &str) -> Result<String, String> {
    let mut c = Command::new(shell);
    if login {
        c.arg("-l");
    }
    let out = c
        .arg("-c")
        .arg(cmd)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", shell.display()))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// ---------------------------------------------------------------------------
// MCP client (the "after" side talks to a real `nitrosh mcp` over stdio)
// ---------------------------------------------------------------------------

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    next_id: u64,
}

impl Mcp {
    fn start(exe: &Path) -> Result<Self, String> {
        let mut child = Command::new(exe)
            .arg("mcp")
            .env("NITROSH_NO_METRICS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to start `nitrosh mcp`: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let out = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let mut mcp = Self { child, stdin, out, next_id: 1 };
        mcp.request(
            "initialize",
            json!({"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "nitrosh-bench", "version": "1"}}),
        )?;
        mcp.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(mcp)
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        let mut line = v.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).and_then(|_| self.stdin.flush()).map_err(|e| e.to_string())
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.out.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                return Err("nitrosh mcp closed stdout".into());
            }
            let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(format!("MCP error: {err}"));
                }
                return Ok(v);
            }
        }
    }

    fn tool(&mut self, name: &str, args: Value) -> Result<String, String> {
        let v = self.request("tools/call", json!({"name": name, "arguments": args}))?;
        Ok(v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string())
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn is_footer(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('[') && t.ends_with(']') && (t.contains("ms") || t.contains("jobs"))
}

fn strip_footers(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    while lines.last().is_some_and(|l| l.trim().is_empty() || is_footer(l)) {
        lines.pop();
    }
    lines.join("\n")
}

/// Splits a `run_batch` result into per-job stdout (sections start with `=== [N] cmd ===`).
fn split_batch(text: &str, n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("=== [") && t.ends_with("===") {
            if let Some(c) = cur.take() {
                out.push(strip_footers(&c));
            }
            cur = Some(String::new());
        } else if let Some(c) = cur.as_mut() {
            c.push_str(line);
            c.push('\n');
        }
    }
    if let Some(c) = cur.take() {
        out.push(strip_footers(&c));
    }
    out.resize(n, String::new());
    out
}

fn normalize(s: &str) -> String {
    s.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------

pub fn run(opts: &BenchOptions) -> Result<String, String> {
    let shell = resolve_shell(opts.shell.as_deref(), opts.login)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let fixture = std::env::temp_dir().join(format!("nitrosh-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fixture);
    build_fixture(&fixture).map_err(|e| format!("fixture: {e}"))?;
    let cwd = crate::shell::canonicalize_clean(&fixture).unwrap_or_else(|_| fixture.clone());
    let cwd_str = cwd.to_string_lossy().into_owned();

    let runs = opts.runs.max(1);
    let t = Instant::now();
    let mut mcp = Mcp::start(&exe)?;
    let server_start_ms = t.elapsed().as_secs_f64() * 1000.0;

    let mut results = Vec::new();
    for w in workloads() {
        eprintln!("nitrosh bench: {} ...", w.id);
        let r = w.runs_override.unwrap_or(runs);
        let mut before_t = Vec::with_capacity(r);
        let mut after_t = Vec::with_capacity(r);
        let mut before_out: Vec<String> = Vec::new();
        let mut after_out: Vec<String> = Vec::new();
        for _ in 0..r {
            let t = Instant::now();
            let mut outs = Vec::with_capacity(w.cmds.len());
            for c in &w.cmds {
                outs.push(baseline_run(&shell, opts.login, &cwd, c)?);
            }
            before_t.push(t.elapsed().as_secs_f64() * 1000.0);
            before_out = outs;

            let t = Instant::now();
            let outs = match w.after {
                AfterMode::Sequential => {
                    let mut v = Vec::with_capacity(w.cmds.len());
                    for c in &w.cmds {
                        v.push(strip_footers(&mcp.tool("run", json!({"cmd": c, "cwd": cwd_str}))?));
                    }
                    v
                }
                AfterMode::Batch => {
                    let text = mcp.tool(
                        "run_batch",
                        json!({"cwd": cwd_str, "cmds": w.cmds, "max_output_bytes": 200000}),
                    )?;
                    split_batch(&text, w.cmds.len())
                }
            };
            after_t.push(t.elapsed().as_secs_f64() * 1000.0);
            after_out = outs;
            if std::env::var_os("NITROSH_BENCH_DEBUG").is_some() {
                eprintln!(
                    "  {}: before {:.1} ms, after {:.1} ms",
                    w.id,
                    before_t.last().copied().unwrap_or(0.0),
                    after_t.last().copied().unwrap_or(0.0)
                );
            }
        }
        let mut mismatches = Vec::new();
        for (i, c) in w.cmds.iter().enumerate() {
            let b = normalize(before_out.get(i).map(String::as_str).unwrap_or(""));
            let a = normalize(after_out.get(i).map(String::as_str).unwrap_or(""));
            if a != b && !mismatches.iter().any(|m: &String| m.starts_with(&format!("`{c}`"))) {
                mismatches.push(format!(
                    "`{c}`: before={:?} after={:?}",
                    b.chars().take(120).collect::<String>(),
                    a.chars().take(120).collect::<String>()
                ));
            }
        }
        let before_ms = median(before_t);
        let after_ms = median(after_t);
        results.push(WorkloadResult {
            id: w.id.into(),
            title: w.title.into(),
            commands: w.cmds.len(),
            before_ms,
            after_ms,
            speedup: before_ms / after_ms.max(0.001),
            identical: mismatches.is_empty(),
            mismatches,
        });
    }
    drop(mcp);
    let _ = std::fs::remove_dir_all(&fixture);

    let total_before_ms: f64 = results.iter().map(|r| r.before_ms).sum();
    let total_after_ms: f64 = results.iter().map(|r| r.after_ms).sum();
    let os = std::env::consts::OS.to_string();
    let report = BenchReport {
        nitrosh: env!("CARGO_PKG_VERSION").into(),
        os_label: os_label(&os).into(),
        os,
        arch: std::env::consts::ARCH.into(),
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        shell: shell.display().to_string(),
        login: opts.login,
        runs,
        server_start_ms,
        workloads: results,
        total_before_ms,
        total_after_ms,
        speedup: total_before_ms / total_after_ms.max(0.001),
        label: opts.label.clone(),
    };

    let json_text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    let md = render_single(&report);
    if let Some(dir) = &opts.out_dir {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let stem = format!("bench-{}-{}", report.os, report.arch);
        std::fs::write(dir.join(format!("{stem}.json")), &json_text).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{stem}.md")), &md).map_err(|e| e.to_string())?;
    }
    Ok(if opts.json { json_text } else { md })
}

fn os_label(os: &str) -> &str {
    match os {
        "macos" => "macOS",
        "linux" => "Linux",
        "windows" => "Windows",
        other => other,
    }
}

fn fmt_ms(ms: f64) -> String {
    if ms >= 1000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else if ms >= 100.0 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

fn fmt_x(x: f64) -> String {
    if x >= 10.0 {
        format!("{x:.0}×")
    } else {
        format!("{x:.1}×")
    }
}

fn platform_name(r: &BenchReport) -> String {
    r.label.clone().unwrap_or_else(|| format!("{} ({})", r.os_label, r.arch))
}

fn render_single(r: &BenchReport) -> String {
    let mut s = String::new();
    s.push_str(&format!("### {} — {} faster overall\n\n", platform_name(r), fmt_x(r.speedup)));
    s.push_str(&format!(
        "Before: a fresh `{} {}` per command, output captured — how agent shell tools run commands. After: the same command text sent to `nitrosh mcp` over JSON-RPC. Median of {} runs · {} CPUs · nitrosh {}.\n\n",
        r.shell,
        if r.login { "-l -c" } else { "-c" },
        r.runs,
        r.cpus,
        r.nitrosh
    ));
    s.push_str("| Workload | Before | After | Speedup | Same output |\n|---|---:|---:|---:|:---:|\n");
    for w in &r.workloads {
        s.push_str(&format!(
            "| {} | {} | {} | **{}** | {} |\n",
            w.title,
            fmt_ms(w.before_ms),
            fmt_ms(w.after_ms),
            fmt_x(w.speedup),
            if w.identical { "✅" } else { "⚠️" }
        ));
    }
    let same = r.workloads.iter().filter(|w| w.identical).count();
    s.push_str(&format!(
        "| **Total** | **{}** | **{}** | **{}** | {}/{} |\n",
        fmt_ms(r.total_before_ms),
        fmt_ms(r.total_after_ms),
        fmt_x(r.speedup),
        same,
        r.workloads.len()
    ));
    let mism: Vec<&String> = r.workloads.iter().flat_map(|w| &w.mismatches).collect();
    if !mism.is_empty() {
        s.push_str("\nOutput differences:\n");
        for m in mism {
            s.push_str(&format!("- {m}\n"));
        }
    }
    s
}

/// Merges per-platform JSON reports into one README section (summary table, charts, details).
pub fn render(files: &[PathBuf]) -> Result<String, String> {
    let mut reports: Vec<BenchReport> = Vec::new();
    for f in files {
        let raw = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        reports.push(serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", f.display()))?);
    }
    let order = |os: &str| match os {
        "macos" => 0,
        "linux" => 1,
        "windows" => 2,
        _ => 3,
    };
    reports.sort_by_key(|r| (order(&r.os), r.arch.clone()));
    if reports.is_empty() {
        return Err("no reports".into());
    }

    let mut s = String::new();
    // Summary: one row per platform.
    s.push_str("| | Before | After nitrosh | Faster | Same results |\n|---|---:|---:|:---:|:---:|\n");
    for r in &reports {
        let same = r.workloads.iter().filter(|w| w.identical).count();
        let (b2, a2) = r
            .workloads
            .iter()
            .filter(|w| w.id != "bgjob")
            .fold((0.0, 0.0), |(b, a), w| (b + w.before_ms, a + w.after_ms));
        let _ = (b2, a2);
        s.push_str(&format!(
            "| **{}** | {} | {} | **{}** | {} {}/{} |\n",
            platform_name(r),
            fmt_ms(r.total_before_ms),
            fmt_ms(r.total_after_ms),
            fmt_x(r.speedup),
            if same == r.workloads.len() { "✅" } else { "⚠️" },
            same,
            r.workloads.len()
        ));
    }

    // Charts: total time before vs after per platform (seconds), and speedup per workload.
    let names: Vec<String> = reports.iter().map(|r| format!("\"{}\"", platform_name(r))).collect();
    let max_before = reports.iter().map(|r| r.total_before_ms / 1000.0).fold(0.0, f64::max);
    s.push_str("\n```mermaid\n---\nconfig:\n  xyChart:\n    width: 700\n    height: 320\n  themeVariables:\n    xyChart:\n      plotColorPalette: \"#9ca3af, #22c55e\"\n---\nxychart-beta\n");
    s.push_str("  title \"Same work, total seconds (grey = before, green = with nitrosh)\"\n");
    s.push_str(&format!("  x-axis [{}]\n", names.join(", ")));
    s.push_str(&format!("  y-axis \"seconds\" 0 --> {:.1}\n", (max_before * 1.15).max(0.5)));
    s.push_str(&format!(
        "  bar [{}]\n",
        reports.iter().map(|r| format!("{:.2}", r.total_before_ms / 1000.0)).collect::<Vec<_>>().join(", ")
    ));
    s.push_str(&format!(
        "  bar [{}]\n```\n",
        reports.iter().map(|r| format!("{:.2}", r.total_after_ms / 1000.0)).collect::<Vec<_>>().join(", ")
    ));

    s.push_str("\n<details>\n<summary><b>Per-workload results and charts</b></summary>\n\n");
    // Per-workload matrix: speedup on each platform.
    let ids: Vec<(String, String)> =
        reports[0].workloads.iter().map(|w| (w.id.clone(), w.title.clone())).collect();
    s.push_str("\n| Workload |");
    for r in &reports {
        s.push_str(&format!(" {} |", platform_name(r)));
    }
    s.push_str("\n|---|");
    for _ in &reports {
        s.push_str("---:|");
    }
    s.push('\n');
    for (id, title) in &ids {
        s.push_str(&format!("| {title} |"));
        for r in &reports {
            match r.workloads.iter().find(|w| &w.id == id) {
                Some(w) => s.push_str(&format!(
                    " {} → {} (**{}**) |",
                    fmt_ms(w.before_ms),
                    fmt_ms(w.after_ms),
                    fmt_x(w.speedup)
                )),
                None => s.push_str(" – |"),
            }
        }
        s.push('\n');
    }

    fn short(id: &str) -> &str {
        match id {
            "micro" => "micro x50",
            "batch" => "15 checks",
            "search" => "6 searches",
            "logs" => "log awk",
            "bgjob" => "bg job",
            other => other,
        }
    }
    for r in &reports {
        let maxx = r.workloads.iter().map(|w| w.speedup).fold(0.0, f64::max);
        s.push_str(&format!(
            "\n```mermaid\n---\nconfig:\n  xyChart:\n    width: 700\n    height: 260\n  themeVariables:\n    xyChart:\n      plotColorPalette: \"#22c55e\"\n---\nxychart-beta\n  title \"{} — speedup per workload (×)\"\n  x-axis [{}]\n  y-axis \"times faster\" 0 --> {:.0}\n  bar [{}]\n```\n",
            platform_name(r),
            r.workloads.iter().map(|w| format!("\"{}\"", short(&w.id))).collect::<Vec<_>>().join(", "),
            (maxx * 1.15).ceil().max(2.0),
            r.workloads.iter().map(|w| format!("{:.1}", w.speedup)).collect::<Vec<_>>().join(", ")
        ));
    }

    // Collapsible per-platform details.
    for r in &reports {
        s.push_str(&format!(
            "\n<details>\n<summary>{} details ({} CPUs, baseline <code>{}</code>)</summary>\n\n{}\n</details>\n",
            platform_name(r),
            r.cpus,
            r.shell,
            render_single(r)
        ));
    }
    s.push_str("\n</details>\n");
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_batch_extracts_each_job_stdout() {
        let text = "=== [1] echo a ===\na\n[1ms · built-in]\n\n=== [2] echo b ===\nb\nc\n[0ms · built-in]\n\n[2ms · 2 jobs · 2 built-in]";
        assert_eq!(split_batch(text, 2), vec!["a".to_string(), "b\nc".to_string()]);
    }

    #[test]
    fn normalize_ignores_padding_differences() {
        assert_eq!(normalize("   60000\n"), normalize("60000"));
        assert_eq!(normalize(" 12 INFO\n  3 WARN"), "12 INFO\n3 WARN");
    }

    #[test]
    fn fixture_is_deterministic() {
        let a = std::env::temp_dir().join(format!("nitrosh-fixture-a-{}", std::process::id()));
        let b = std::env::temp_dir().join(format!("nitrosh-fixture-b-{}", std::process::id()));
        build_fixture(&a).unwrap();
        build_fixture(&b).unwrap();
        for rel in ["app.log", "words.txt", "src/mod_3/file_7.rs"] {
            assert_eq!(std::fs::read(a.join(rel)).unwrap(), std::fs::read(b.join(rel)).unwrap(), "{rel}");
        }
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }
}
