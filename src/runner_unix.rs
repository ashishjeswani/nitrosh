//! POSIX (macOS / Linux) process runner with the same API surface as `runner_win.rs`.
//!
//! Windows concept            → Unix equivalent used here
//! ---------------------------------------------------------------------------
//! Job Object (kill-on-close) → dedicated process group (`setpgid(0, 0)`), `killpg` on drop
//! IOCP overlapped pipe reads → non-blocking pipes multiplexed with `poll(2)`
//! Manual-reset event         → self-pipe + `AtomicBool` (readable once signalled, never drained)
//! ACTIVE_PROCESS_ZERO        → `kill(-pgid, 0)` liveness probe once the primary has exited
//! cmd.exe /d /s /c "<raw>"   → `/bin/sh -c "<raw>"`
//!
//! The orphaned-pipe guarantee is preserved: when the primary process exits but a background
//! descendant still holds stdout/stderr open, the group is killed after a short grace period
//! instead of waiting for EOF forever.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const MAX_PIPE_CAPTURE_BYTES: usize = 16 * 1024 * 1024;

/// Grace period after the primary exits before a group still holding our pipes is killed.
const ORPHAN_PIPE_GRACE: Duration = Duration::from_millis(150);

/// When a bounded pipe capture truncates a valid UTF-8 stream mid-codepoint,
/// drop the trailing incomplete 1-3 byte sequence.
pub(crate) fn trim_truncated_utf8_tail(buf: &mut Vec<u8>) {
    if let Err(err) = std::str::from_utf8(buf) {
        if err.error_len().is_none() {
            buf.truncate(err.valid_up_to());
        }
    }
}

// ---------------------------------------------------------------------------
// Handles
// ---------------------------------------------------------------------------

enum HandleKind {
    /// A plain file descriptor (pipe end).
    Fd(OwnedFd),
    /// Manual-reset event: `read_fd` becomes readable once signalled.
    Event {
        read_fd: OwnedFd,
        write_fd: OwnedFd,
        signaled: AtomicBool,
    },
    /// A process group (Job Object analogue).
    Group { pgid: libc::pid_t },
}

/// Opaque RAII handle (file descriptor, event or process group).
pub struct OwnedHandle(HandleKind);

impl OwnedHandle {
    fn fd(&self) -> RawFd {
        match &self.0 {
            HandleKind::Fd(fd) => fd.as_raw_fd(),
            HandleKind::Event { read_fd, .. } => read_fd.as_raw_fd(),
            HandleKind::Group { .. } => -1,
        }
    }

    fn is_signaled(&self) -> bool {
        match &self.0 {
            HandleKind::Event { signaled, .. } => signaled.load(Ordering::Acquire),
            _ => false,
        }
    }
}

fn set_nonblocking(fd: RawFd) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

fn set_cloexec(fd: RawFd) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
        }
    }
}

/// Creates an unsignalled manual-reset event.
pub fn create_manual_reset_event() -> Result<OwnedHandle, String> {
    let mut fds = [0 as libc::c_int; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(format!("pipe failed: {}", std::io::Error::last_os_error()));
    }
    for fd in fds {
        set_cloexec(fd);
        set_nonblocking(fd);
    }
    let (read_fd, write_fd) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    Ok(OwnedHandle(HandleKind::Event {
        read_fd,
        write_fd,
        signaled: AtomicBool::new(false),
    }))
}

/// Signals an event (idempotent; stays signalled).
pub fn signal_event(handle: &OwnedHandle) {
    if let HandleKind::Event {
        write_fd, signaled, ..
    } = &handle.0
    {
        if !signaled.swap(true, Ordering::AcqRel) {
            let b = [1u8];
            unsafe {
                libc::write(write_fd.as_raw_fd(), b.as_ptr().cast(), 1);
            }
        }
    }
}

/// Blocks until `handle` (an event) is signalled or `timeout` passes. Returns true if signalled.
#[allow(dead_code)]
pub(crate) fn wait_event(handle: &OwnedHandle, timeout: Option<Duration>) -> bool {
    if handle.is_signaled() {
        return true;
    }
    let mut pfd = libc::pollfd {
        fd: handle.fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = timeout.map(|d| d.as_millis().min(i32::MAX as u128) as i32).unwrap_or(-1);
    unsafe {
        libc::poll(&mut pfd, 1, ms);
    }
    handle.is_signaled()
}

// ---------------------------------------------------------------------------
// Environment + executable resolution
// ---------------------------------------------------------------------------

/// Result from `run_external`.
pub struct ExternalResult {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: i32,
    pub reaped_helpers: usize,
    pub timed_out: bool,
}

static ENV_CACHE: OnceLock<HashMap<OsString, OsString>> = OnceLock::new();

pub fn cached_process_env_ref() -> &'static HashMap<OsString, OsString> {
    ENV_CACHE.get_or_init(|| std::env::vars_os().collect())
}

pub fn cached_process_env() -> HashMap<OsString, OsString> {
    cached_process_env_ref().clone()
}

fn is_executable_file(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(m) => m.is_file() && m.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

fn path_dirs(cwd: &Path, env: &HashMap<OsString, OsString>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(pv) = env.get(OsStr::new("PATH")) {
        for seg in std::env::split_paths(pv) {
            // POSIX: an empty PATH segment means the current directory.
            let dir = if seg.as_os_str().is_empty() {
                cwd.to_path_buf()
            } else if seg.is_relative() {
                cwd.join(seg)
            } else {
                seg
            };
            if !out.contains(&dir) {
                out.push(dir);
            }
        }
    }
    out
}

fn format_command_not_found(raw: &str) -> String {
    format!("{raw}: command not found")
}

type PathCacheKey = (u64, String, String);

struct CachedPathEntry {
    resolved: PathBuf,
    dirs: Vec<(PathBuf, Option<u128>)>,
}

static PATH_CACHE: OnceLock<parking_lot::RwLock<HashMap<PathCacheKey, CachedPathEntry>>> =
    OnceLock::new();

fn dir_mtime_ns(dir: &Path) -> Option<u128> {
    std::fs::metadata(dir)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
}

fn hash_os_str(s: &OsStr) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Resolves an external executable via `PATH` (POSIX rules: names containing `/` are paths).
pub fn resolve_executable(
    cmd_name: &OsStr,
    cwd: &Path,
    env: &HashMap<OsString, OsString>,
) -> Result<PathBuf, String> {
    let raw = cmd_name.to_string_lossy();
    if raw.is_empty() || cmd_name.as_bytes().contains(&0) {
        return Err(format_command_not_found(&raw));
    }
    if raw.contains('/') {
        let p = PathBuf::from(cmd_name);
        let candidate = if p.is_absolute() { p } else { cwd.join(p) };
        return if is_executable_file(&candidate) {
            Ok(candidate)
        } else {
            Err(format_command_not_found(&raw))
        };
    }

    let path_hash = env.get(OsStr::new("PATH")).map(|p| hash_os_str(p)).unwrap_or(0);
    let path_has_relative = env
        .get(OsStr::new("PATH"))
        .map(|pv| std::env::split_paths(pv).any(|s| s.as_os_str().is_empty() || s.is_relative()))
        .unwrap_or(false);
    let cwd_key = if path_has_relative {
        cwd.to_string_lossy().into_owned()
    } else {
        String::new()
    };
    let key: PathCacheKey = (path_hash, cwd_key, raw.to_string());
    let cache = PATH_CACHE.get_or_init(|| parking_lot::RwLock::new(HashMap::new()));
    {
        let guard = cache.read();
        if let Some(entry) = guard.get(&key) {
            let fresh = entry.dirs.iter().all(|(d, mt)| dir_mtime_ns(d) == *mt);
            if fresh && is_executable_file(&entry.resolved) {
                return Ok(entry.resolved.clone());
            }
        }
    }

    let mut dirs = Vec::new();
    let mut found = None;
    for dir in path_dirs(cwd, env) {
        dirs.push((dir.clone(), dir_mtime_ns(&dir)));
        let cand = dir.join(cmd_name);
        if is_executable_file(&cand) {
            found = Some(cand);
            break;
        }
    }
    let resolved = found.ok_or_else(|| format_command_not_found(&raw))?;
    let mut guard = cache.write();
    if guard.len() >= 256 {
        guard.clear();
    }
    guard.insert(
        key,
        CachedPathEntry {
            resolved: resolved.clone(),
            dirs,
        },
    );
    Ok(resolved)
}

/// Resolves ALL matching executables on `PATH` (for `which -a`).
pub fn resolve_all_executables(
    cmd_name: &OsStr,
    cwd: &Path,
    env: &HashMap<OsString, OsString>,
) -> Vec<PathBuf> {
    let raw = cmd_name.to_string_lossy();
    if raw.is_empty() || cmd_name.as_bytes().contains(&0) {
        return Vec::new();
    }
    if raw.contains('/') {
        let p = PathBuf::from(cmd_name);
        let c = if p.is_absolute() { p } else { cwd.join(p) };
        return if is_executable_file(&c) { vec![c] } else { Vec::new() };
    }
    path_dirs(cwd, env)
        .into_iter()
        .map(|d| d.join(cmd_name))
        .filter(|c| is_executable_file(c))
        .collect()
}

// ---------------------------------------------------------------------------
// Child process driver
// ---------------------------------------------------------------------------

pub(crate) type StreamChunkCb = Box<dyn FnMut(&[u8]) + Send>;

/// Sink for pipe reads (`run_external` uses `Capped`, `session.rs` uses `Stream`).
pub(crate) enum PipeSink {
    Capped {
        buf: Vec<u8>,
        max_bytes: usize,
        truncated: bool,
    },
    Stream(StreamChunkCb),
}

impl PipeSink {
    pub(crate) fn capped(max_bytes: usize) -> Self {
        Self::Capped {
            buf: Vec::new(),
            max_bytes,
            truncated: false,
        }
    }

    pub(crate) fn stream<F: FnMut(&[u8]) + Send + 'static>(f: F) -> Self {
        Self::Stream(Box::new(f))
    }

    fn push(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        match self {
            Self::Capped {
                buf,
                max_bytes,
                truncated,
            } => {
                if buf.len() < *max_bytes {
                    let take = chunk.len().min(*max_bytes - buf.len());
                    buf.extend_from_slice(&chunk[..take]);
                    if take < chunk.len() {
                        *truncated = true;
                    }
                } else {
                    *truncated = true;
                }
            }
            Self::Stream(cb) => cb(chunk),
        }
    }

    pub(crate) fn take_bytes(&mut self) -> Vec<u8> {
        match self {
            Self::Capped { buf, truncated, .. } => {
                let mut out = std::mem::take(buf);
                if *truncated {
                    trim_truncated_utf8_tail(&mut out);
                }
                out
            }
            Self::Stream(_) => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChildMode {
    OneShot,
    Session,
}

#[derive(Default)]
pub(crate) struct ChildHooks<'a> {
    pub(crate) on_primary_exit: Option<&'a mut (dyn FnMut(i32) + Send)>,
    pub(crate) on_stdout_eof: Option<&'a mut (dyn FnMut() + Send)>,
    pub(crate) on_stderr_eof: Option<&'a mut (dyn FnMut() + Send)>,
}

impl ChildHooks<'_> {
    fn notify_primary_exit(&mut self, code: i32) {
        if let Some(cb) = self.on_primary_exit.as_mut() {
            cb(code);
        }
    }

    fn notify_pipe_eof(&mut self, is_stdout: bool) {
        if is_stdout {
            if let Some(cb) = self.on_stdout_eof.as_mut() {
                cb();
            }
        } else if let Some(cb) = self.on_stderr_eof.as_mut() {
            cb();
        }
    }
}

pub(crate) struct ChildOutcome {
    pub(crate) exit_code: i32,
    pub(crate) reaped_helpers: usize,
    pub(crate) timed_out: bool,
}

struct PipeReader {
    fd: Option<OwnedFd>,
}

impl PipeReader {
    fn eof(&self) -> bool {
        self.fd.is_none()
    }

    /// Reads everything currently available. Returns true when EOF was reached.
    fn drain(&mut self, sink: &mut PipeSink, buf: &mut [u8]) -> bool {
        let Some(fd) = &self.fd else { return true };
        loop {
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                sink.push(&buf[..n as usize]);
                continue;
            }
            if n == 0 {
                self.fd = None;
                return true;
            }
            let err = std::io::Error::last_os_error();
            match err.kind() {
                ErrorKind::Interrupted => continue,
                ErrorKind::WouldBlock => return false,
                _ => {
                    self.fd = None;
                    return true;
                }
            }
        }
    }
}

fn exit_code_of(status: std::process::ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|s| 128 + s))
        .unwrap_or(1)
}

fn group_alive(pgid: libc::pid_t) -> bool {
    if pgid <= 0 {
        return false;
    }
    let r = unsafe { libc::kill(-pgid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn kill_group(pgid: libc::pid_t) {
    if pgid > 0 {
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
}

/// Process-group child driver used by `run_external` and `session.rs`.
pub(crate) struct ManagedChild {
    child: Child,
    stdout: PipeReader,
    stderr: PipeReader,
    stdin_write: Option<OwnedHandle>,
    job: Arc<OwnedHandle>,
    pid: u32,
    reaped: bool,
}

impl ManagedChild {
    pub(crate) fn spawn(
        program: &Path,
        args: &[OsString],
        cwd: &Path,
        env: &HashMap<OsString, OsString>,
    ) -> Result<Self, String> {
        let mut cmd = Command::new(program);
        cmd.args(args);
        match Self::spawn_command(cmd, cwd, env) {
            Err(e) if e.raw_os_error() == Some(libc::ENOEXEC) => {
                // Script without a shebang: POSIX shells run it with `sh`.
                let mut cmd = Command::new("/bin/sh");
                cmd.arg(program).args(args);
                Self::spawn_command(cmd, cwd, env).map_err(|e| spawn_err(program, e))
            }
            other => other.map_err(|e| spawn_err(program, e)),
        }
    }

    /// Runs `command` through `/bin/sh -c` (the Unix analogue of the `cmd.exe` raw fallback).
    pub(crate) fn spawn_cmd_raw(
        command: &str,
        cwd: &Path,
        env: &HashMap<OsString, OsString>,
    ) -> Result<Self, String> {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(command);
        Self::spawn_command(cmd, cwd, env).map_err(|e| format!("/bin/sh: {e}"))
    }

    fn spawn_command(
        mut cmd: Command,
        cwd: &Path,
        env: &HashMap<OsString, OsString>,
    ) -> std::io::Result<Self> {
        cmd.env_clear()
            .envs(env)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = cmd.spawn()?;
        let pid = child.id();
        let to_fd = |fd: RawFd| -> OwnedFd {
            set_nonblocking(fd);
            unsafe { OwnedFd::from_raw_fd(fd) }
        };
        let stdout = child.stdout.take().map(|s| to_fd(s.into_raw_fd()));
        let stderr = child.stderr.take().map(|s| to_fd(s.into_raw_fd()));
        let stdin = child
            .stdin
            .take()
            .map(|s| OwnedHandle(HandleKind::Fd(unsafe { OwnedFd::from_raw_fd(s.into_raw_fd()) })));
        Ok(Self {
            child,
            stdout: PipeReader { fd: stdout },
            stderr: PipeReader { fd: stderr },
            stdin_write: stdin,
            job: Arc::new(OwnedHandle(HandleKind::Group {
                pgid: pid as libc::pid_t,
            })),
            pid,
            reaped: false,
        })
    }

    pub(crate) fn pid(&self) -> u32 {
        self.pid
    }

    pub(crate) fn job(&self) -> &Arc<OwnedHandle> {
        &self.job
    }

    pub(crate) fn take_stdin_write(&mut self) -> Option<OwnedHandle> {
        self.stdin_write.take()
    }

    fn pgid(&self) -> libc::pid_t {
        self.pid as libc::pid_t
    }

    fn try_reap(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(st)) => {
                self.reaped = true;
                Some(exit_code_of(st))
            }
            Ok(None) => None,
            Err(_) => {
                self.reaped = true;
                Some(1)
            }
        }
    }

    pub(crate) fn drive(
        &mut self,
        mode: ChildMode,
        stdout_sink: &mut PipeSink,
        stderr_sink: &mut PipeSink,
        deadline: Option<Instant>,
        abort: (&AtomicBool, Option<&OwnedHandle>),
        mut hooks: ChildHooks<'_>,
    ) -> ChildOutcome {
        let (abort_flag, abort_event) = abort;
        let aborted = || {
            abort_flag.load(Ordering::Acquire) || abort_event.is_some_and(|e| e.is_signaled())
        };

        if aborted() || deadline.is_some_and(|dl| Instant::now() >= dl) {
            kill_group(self.pgid());
            let _ = self.child.kill();
            return ChildOutcome {
                exit_code: 124,
                reaped_helpers: 0,
                timed_out: true,
            };
        }

        let mut buf = vec![0u8; 64 * 1024];
        let mut primary_code: Option<i32> = None;
        let mut orphan_deadline: Option<Instant> = None;
        let mut reaped_helpers = 0usize;
        let mut timed_out = false;
        let mut idle_spins: u32 = 0;
        let mut out_eof_sent = false;
        let mut err_eof_sent = false;

        loop {
            // Pipes first so output is never lost to a race with exit.
            if !self.stdout.eof() && self.stdout.drain(stdout_sink, &mut buf) {
                // fallthrough; EOF hook below
            }
            if !self.stderr.eof() && self.stderr.drain(stderr_sink, &mut buf) {}
            if self.stdout.eof() && !out_eof_sent {
                out_eof_sent = true;
                hooks.notify_pipe_eof(true);
            }
            if self.stderr.eof() && !err_eof_sent {
                err_eof_sent = true;
                hooks.notify_pipe_eof(false);
            }

            if primary_code.is_none() {
                if let Some(code) = self.try_reap() {
                    primary_code = Some(code);
                    hooks.notify_primary_exit(code);
                }
            }

            let pipes_done = self.stdout.eof() && self.stderr.eof();
            if let Some(_code) = primary_code {
                match mode {
                    ChildMode::Session => {
                        if pipes_done {
                            break;
                        }
                    }
                    ChildMode::OneShot => {
                        if pipes_done {
                            // Primary done and pipes closed: reap leftover background helpers
                            // (Job Object kill-on-close semantics).
                            if group_alive(self.pgid()) {
                                reaped_helpers = 1;
                                kill_group(self.pgid());
                            }
                            break;
                        }
                    }
                }
                // Primary exited but a descendant still holds a pipe open.
                let dl = *orphan_deadline.get_or_insert_with(|| Instant::now() + ORPHAN_PIPE_GRACE);
                if Instant::now() >= dl {
                    if group_alive(self.pgid()) {
                        reaped_helpers = reaped_helpers.max(1);
                        kill_group(self.pgid());
                    }
                    // Collect whatever is already buffered, then close our ends.
                    self.stdout.drain(stdout_sink, &mut buf);
                    self.stderr.drain(stderr_sink, &mut buf);
                    if !self.stdout.eof() {
                        self.stdout.fd = None;
                        hooks.notify_pipe_eof(true);
                    }
                    if !self.stderr.eof() {
                        self.stderr.fd = None;
                        hooks.notify_pipe_eof(false);
                    }
                    break;
                }
            }

            if aborted() || deadline.is_some_and(|dl| Instant::now() >= dl) {
                timed_out = true;
                break;
            }

            // Wait for pipe activity, abort, or the next timer.
            let mut pfds: Vec<libc::pollfd> = Vec::with_capacity(3);
            for r in [&self.stdout, &self.stderr] {
                if let Some(fd) = &r.fd {
                    pfds.push(libc::pollfd {
                        fd: fd.as_raw_fd(),
                        events: libc::POLLIN,
                        revents: 0,
                    });
                }
            }
            if let Some(ev) = abort_event {
                pfds.push(libc::pollfd {
                    fd: ev.fd(),
                    events: libc::POLLIN,
                    revents: 0,
                });
            }
            // Process exit is not pollable portably, so while the primary runs we wake
            // periodically to `try_wait` (fast at first, backing off to 20 ms).
            let mut wait_ms: i64 = if primary_code.is_none() {
                idle_spins += 1;
                match idle_spins {
                    0..=20 => 1,
                    21..=60 => 5,
                    _ => 20,
                }
            } else {
                10
            };
            for dl in [deadline, orphan_deadline].into_iter().flatten() {
                let rem = dl.saturating_duration_since(Instant::now()).as_millis() as i64;
                wait_ms = wait_ms.min(rem.max(0));
            }
            let n = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, wait_ms as i32) };
            if n > 0 {
                idle_spins = 0;
            }
        }

        if timed_out {
            if group_alive(self.pgid()) {
                reaped_helpers = reaped_helpers.max(1);
            }
            kill_group(self.pgid());
            let _ = self.child.kill();
            let drain_dl = Instant::now() + Duration::from_millis(50);
            while (!self.stdout.eof() || !self.stderr.eof()) && Instant::now() < drain_dl {
                self.stdout.drain(stdout_sink, &mut buf);
                self.stderr.drain(stderr_sink, &mut buf);
                thread::sleep(Duration::from_millis(2));
            }
            self.stdout.fd = None;
            self.stderr.fd = None;
            return ChildOutcome {
                exit_code: 124,
                reaped_helpers,
                timed_out: true,
            };
        }

        let exit_code = match primary_code {
            Some(c) => c,
            None => {
                kill_group(self.pgid());
                self.child.wait().map(exit_code_of).unwrap_or(1)
            }
        };
        ChildOutcome {
            exit_code,
            reaped_helpers,
            timed_out: false,
        }
    }
}

impl Drop for ManagedChild {
    fn drop(&mut self) {
        // Kill-on-close semantics for the whole process group.
        kill_group(self.pgid());
        if !self.reaped {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn spawn_err(program: &Path, e: std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => format!("{}: command not found", program.display()),
        ErrorKind::PermissionDenied => format!("{}: permission denied", program.display()),
        _ => format!("{}: failed to spawn: {e}", program.display()),
    }
}

/// Reads a pipe handle to EOF, keeping at most `MAX_PIPE_CAPTURE_BYTES`.
#[allow(dead_code)]
pub fn read_pipe_to_end(handle: OwnedHandle) -> Vec<u8> {
    let HandleKind::Fd(fd) = handle.0 else {
        return Vec::new();
    };
    let mut f = std::fs::File::from(fd);
    let mut out = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < MAX_PIPE_CAPTURE_BYTES {
                    let take = n.min(MAX_PIPE_CAPTURE_BYTES - out.len());
                    out.extend_from_slice(&buf[..take]);
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    out
}

/// Writes bytes to a pipe handle (blocking).
pub fn write_all_handle(handle: &OwnedHandle, mut data: &[u8]) -> Result<(), String> {
    let fd = match &handle.0 {
        HandleKind::Fd(fd) => fd.as_raw_fd(),
        _ => return Err("write_all_handle: not a pipe".to_string()),
    };
    while !data.is_empty() {
        let n = unsafe { libc::write(fd, data.as_ptr().cast(), data.len()) };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("write failed: {err}"));
        }
        if n == 0 {
            return Err("write wrote 0 bytes".to_string());
        }
        data = &data[n as usize..];
    }
    Ok(())
}

/// Runs an external executable in its own process group, capturing stdout/stderr.
#[allow(clippy::too_many_arguments)]
pub fn run_external<R: Read + Send + 'static>(
    program: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &HashMap<OsString, OsString>,
    stdin_reader: Option<R>,
    deadline: Option<Instant>,
    abort_flag: &AtomicBool,
    abort_event: Option<&OwnedHandle>,
) -> Result<ExternalResult, String> {
    if abort_flag.load(Ordering::Relaxed) || deadline.is_some_and(|dl| Instant::now() >= dl) {
        return Ok(ExternalResult {
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit_code: 124,
            reaped_helpers: 0,
            timed_out: true,
        });
    }

    let mut child = ManagedChild::spawn(program, args, cwd, env)?;
    let stdin_handle = child.take_stdin_write();

    let stdin_thread = match (stdin_reader, stdin_handle) {
        (Some(mut reader), Some(h)) => Some(thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if write_all_handle(&h, &buf[..n]).is_err() {
                            break;
                        }
                    }
                }
            }
            drop(h);
        })),
        (_, h) => {
            drop(h);
            None
        }
    };

    let mut stdout_sink = PipeSink::capped(MAX_PIPE_CAPTURE_BYTES);
    let mut stderr_sink = PipeSink::capped(MAX_PIPE_CAPTURE_BYTES);
    let outcome = child.drive(
        ChildMode::OneShot,
        &mut stdout_sink,
        &mut stderr_sink,
        deadline,
        (abort_flag, abort_event),
        ChildHooks::default(),
    );
    drop(child);
    drop(stdin_thread);

    Ok(ExternalResult {
        stdout: stdout_sink.take_bytes(),
        stderr: stderr_sink.take_bytes(),
        exit_code: outcome.exit_code,
        reaped_helpers: outcome.reaped_helpers,
        timed_out: outcome.timed_out,
    })
}

/// Returns `(mount point, filesystem type, is_refs)` for the volume hosting `path`.
pub fn inspect_volume(path: &Path) -> Option<(String, String, bool)> {
    #[cfg(target_os = "macos")]
    {
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut st: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(c.as_ptr(), &mut st) } != 0 {
            return None;
        }
        let cstr = |a: &[libc::c_char]| -> String {
            let bytes: Vec<u8> = a.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        Some((cstr(&st.f_mntonname), cstr(&st.f_fstypename), false))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let canon = std::fs::canonicalize(path).ok()?;
        let mounts = std::fs::read_to_string("/proc/self/mounts").ok()?;
        let mut best: Option<(String, String)> = None;
        for line in mounts.lines() {
            let mut it = line.split_whitespace();
            let (_dev, mnt, fstype) = (it.next()?, it.next()?, it.next()?);
            if canon.starts_with(mnt) && best.as_ref().is_none_or(|(m, _)| mnt.len() > m.len()) {
                best = Some((mnt.to_string(), fstype.to_string()));
            }
        }
        best.map(|(m, f)| (m, f, false))
    }
}

/// Kills every process in a group handle (used by `session.rs`).
pub fn terminate_job(job: &OwnedHandle, _exit_code: u32) {
    if let HandleKind::Group { pgid } = job.0 {
        kill_group(pgid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> HashMap<OsString, OsString> {
        cached_process_env()
    }

    #[test]
    fn runs_echo_and_captures_stdout() {
        let sh = resolve_executable(OsStr::new("sh"), Path::new("/"), &env()).unwrap();
        let abort = AtomicBool::new(false);
        let r = run_external::<std::io::Empty>(
            &sh,
            &["-c".into(), "echo hi; echo err >&2; exit 3".into()],
            Path::new("/"),
            &env(),
            None,
            None,
            &abort,
            None,
        )
        .unwrap();
        assert_eq!(r.stdout, b"hi\n");
        assert_eq!(r.stderr, b"err\n");
        assert_eq!(r.exit_code, 3);
        assert!(!r.timed_out);
    }

    #[test]
    fn orphaned_background_child_does_not_hang() {
        let sh = resolve_executable(OsStr::new("sh"), Path::new("/"), &env()).unwrap();
        let abort = AtomicBool::new(false);
        let start = Instant::now();
        let r = run_external::<std::io::Empty>(
            &sh,
            &["-c".into(), "sleep 30 & echo done".into()],
            Path::new("/"),
            &env(),
            None,
            Some(Instant::now() + Duration::from_secs(10)),
            &abort,
            None,
        )
        .unwrap();
        assert_eq!(r.stdout, b"done\n");
        assert_eq!(r.exit_code, 0);
        assert!(!r.timed_out);
        assert!(r.reaped_helpers >= 1);
        assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
    }

    #[test]
    fn deadline_kills_and_reports_124() {
        let sh = resolve_executable(OsStr::new("sh"), Path::new("/"), &env()).unwrap();
        let abort = AtomicBool::new(false);
        let r = run_external::<std::io::Empty>(
            &sh,
            &["-c".into(), "sleep 30".into()],
            Path::new("/"),
            &env(),
            None,
            Some(Instant::now() + Duration::from_millis(200)),
            &abort,
            None,
        )
        .unwrap();
        assert!(r.timed_out);
        assert_eq!(r.exit_code, 124);
    }

    #[test]
    fn stdin_is_forwarded() {
        let cat = resolve_executable(OsStr::new("cat"), Path::new("/"), &env()).unwrap();
        let abort = AtomicBool::new(false);
        let r = run_external(
            &cat,
            &[],
            Path::new("/"),
            &env(),
            Some(std::io::Cursor::new(b"piped".to_vec())),
            None,
            &abort,
            None,
        )
        .unwrap();
        assert_eq!(r.stdout, b"piped");
    }

    #[test]
    fn event_signal_wakes_waiter() {
        let ev = create_manual_reset_event().unwrap();
        assert!(!wait_event(&ev, Some(Duration::from_millis(5))));
        signal_event(&ev);
        assert!(wait_event(&ev, Some(Duration::from_millis(5))));
    }
}
