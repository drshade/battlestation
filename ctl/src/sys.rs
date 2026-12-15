//! OS boundaries: state dir, atomic writes, mtimes, the /proc ancestor walk,
//! flock. The compositor boundary lives in [`crate::ipc`]; everything
//! downstream of it takes plain values so it stays testable.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// The user runtime dir every bsctl state path hangs off: XDG_RUNTIME_DIR
/// when set and non-empty, else the systemd-standard `/run/user/<uid>` IF
/// it exists, else `/tmp`. The middle rung is load-bearing: some harnesses
/// spawn MCP servers with a SCRUBBED environment (seen live: Codex 0.142.5
/// dropped XDG_RUNTIME_DIR, so the server wrote a parallel store under
/// /tmp and read an empty session dir — asks landed where no reader
/// looks). The uid derivation needs no env at all, so a scrubbed child
/// still converges on the same dirs as everyone else.
pub fn runtime_dir() -> PathBuf {
    if let Some(v) = env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(v);
    }
    let run = PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }));
    if run.is_dir() {
        return run;
    }
    PathBuf::from("/tmp")
}

/// `<runtime-dir>/battlestation-ws` — the agent-session state dir.
pub fn state_dir() -> PathBuf {
    runtime_dir().join("battlestation-ws")
}

/// Temp-file + rename in the same dir keeps every write atomic for the
/// poller. Parallel hooks use `.<name>.<pid>.tmp` — the leading dot is what makes the
/// pollers' dotfile skip (and `clear`'s `<sid>.*` sweep) ignore them.
pub fn atomic_write_json(dir: &Path, name: &str, rec: &Value) -> io::Result<()> {
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let mut f = fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = f
        .write_all(rec.to_string().as_bytes())
        .and_then(|_| fs::rename(&tmp, dir.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// `os.utime(p)` — bump atime+mtime to now (the marker-refresh fast path).
pub fn touch_now(path: &Path) -> io::Result<()> {
    let now = SystemTime::now();
    let times = fs::FileTimes::new().set_accessed(now).set_modified(now);
    fs::File::options().write(true).open(path)?.set_times(times)
}

/// st_mtime as float seconds since the epoch.
pub fn mtime_f64(md: &fs::Metadata) -> Option<f64> {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
}

/// `time.time()`.
pub fn now_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Walk the /proc ancestor chain from this process: returns (all pids up to
/// init, the nearest ancestor whose comm matches the harness `kind`). The
/// harness process is assumed to be named after its kind — verified live for
/// both current kinds (`claude` → comm `claude`; `codex` → comm `codex`,
/// checked against a running `codex exec`, 2026-07-03). comm is the kernel's
/// 15-char truncation, so a kind longer than 15 chars matches on its
/// truncation; anything looser (prefix match) would self-match other
/// same-named tooling (this binary's own comm is `bsctl`; the sh reference's
/// was `claude-ws-statu`).
pub fn ancestor_chain(kind: &str) -> (Vec<i64>, Option<i64>) {
    let mut pids = Vec::new();
    let mut harness = None;
    let mut pid = std::process::id() as i64;
    while pid > 1 {
        pids.push(pid);
        if harness.is_none()
            && fs::read_to_string(format!("/proc/{pid}/comm"))
                .is_ok_and(|c| comm_matches_kind(c.trim_end_matches('\n'), kind))
        {
            harness = Some(pid);
        }
        match ppid_of(pid) {
            Some(p) if p != pid => pid = p,
            _ => break,
        }
    }
    (pids, harness)
}

/// [`ancestor_chain`] from an arbitrary pid instead of this process.
pub fn ancestors_of(start: i64) -> Vec<i64> {
    let mut pids = Vec::new();
    let mut pid = start;
    while pid > 1 {
        pids.push(pid);
        match ppid_of(pid) {
            Some(p) if p != pid => pid = p,
            _ => break,
        }
    }
    pids
}

/// Resolve the harness process a hook (or MCP server) belongs to, with the
/// Codex correction. Codex runs hooks and MCP servers from one shared
/// `codex app-server` daemon, which hangs under whichever TUI first started
/// it — so ancestry alone names that FIRST session's terminal for EVERY
/// Codex session. When the ancestor harness is such a daemon, re-resolve by
/// working directory: the one live TUI process of this kind (comm == kind,
/// not a daemon) whose cwd is `cwd`. Ambiguous (none, or several TUIs in the
/// same directory) keeps the ancestry answer rather than guessing.
/// Returns (pids to match against the compositor's clients, harness pid).
pub fn resolve_harness(kind: &str, cwd: &str) -> (Vec<i64>, Option<i64>) {
    let (pids, harness) = ancestor_chain(kind);
    let Some(h) = harness else {
        return (pids, harness);
    };
    if !is_daemon_cmdline(&cmdline_of(h)) {
        return (pids, harness);
    }
    match pick_tui(&harness_tuis(kind), cwd) {
        Some(tui) => (ancestors_of(tui), Some(tui)),
        None => (pids, harness),
    }
}

/// A harness process that is a shared daemon rather than an interactive
/// instance (Codex: `codex app-server …`).
fn is_daemon_cmdline(cmdline: &str) -> bool {
    cmdline.contains("app-server")
}

fn cmdline_of(pid: i64) -> String {
    fs::read(format!("/proc/{pid}/cmdline"))
        .map(|b| String::from_utf8_lossy(&b).replace('\0', " "))
        .unwrap_or_default()
}

/// Live interactive harness processes of `kind`: (pid, cwd), daemons excluded.
fn harness_tuis(kind: &str) -> Vec<(i64, String)> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i64>() else {
            continue;
        };
        let comm_ok = fs::read_to_string(format!("/proc/{pid}/comm"))
            .is_ok_and(|c| comm_matches_kind(c.trim_end_matches('\n'), kind));
        if !comm_ok || is_daemon_cmdline(&cmdline_of(pid)) {
            continue;
        }
        if let Ok(cwd) = fs::read_link(format!("/proc/{pid}/cwd")) {
            out.push((pid, cwd.to_string_lossy().into_owned()));
        }
    }
    out
}

/// The pure half of [`resolve_harness`]: exactly one candidate in `cwd`
/// wins; none or several is "unknown".
fn pick_tui(candidates: &[(i64, String)], cwd: &str) -> Option<i64> {
    if cwd.is_empty() {
        return None;
    }
    let mut hits = candidates.iter().filter(|(_, c)| c == cwd).map(|(p, _)| *p);
    let first = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    Some(first)
}

/// [`ancestor_chain`]'s comm rule: exact match, or — for a kind longer than
/// comm's 15-char limit — the kernel's truncation of it (exactly 15 chars
/// AND a prefix of the kind; shorter prefixes are different names).
fn comm_matches_kind(comm: &str, kind: &str) -> bool {
    comm == kind || (comm.len() == 15 && kind.len() > 15 && kind.starts_with(comm))
}

/// PPID = field 4 of /proc/<pid>/stat. The comm field (2) is parenthesised
/// and may contain spaces or parens, so parse from after the LAST ')'.
fn ppid_of(pid: i64) -> Option<i64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// flock(2) on an open file — the usage cache's cross-process serialization
/// (sh reference: flock(1) on fd 9). Blocking mode retries on EINTR, like
/// flock(1); the lock is released when `f` closes (process exit).
pub fn flock_exclusive(f: &fs::File, nonblocking: bool) -> bool {
    use std::os::fd::AsRawFd;
    let op = libc::LOCK_EX | if nonblocking { libc::LOCK_NB } else { 0 };
    loop {
        if unsafe { libc::flock(f.as_raw_fd(), op) } == 0 {
            return true;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return false;
        }
    }
}

/// UTC "%F %T" for debug.log lines. (The sh reference logs local time via
/// date(1); UTC here keeps the binary dependency-free. debug.log is
/// diagnostics, not protocol — the poll side skips it by name.)
pub fn debug_ts() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Days-since-epoch -> (year, month, day). Howard Hinnant's civil_from_days.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1)); // date -ud @1704067200
        assert_eq!(civil_from_days(1_751_414_400 / 86_400), (2025, 7, 2));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29)); // leap day
    }

    #[test]
    fn state_dir_shape() {
        // Can't mutate the env safely in tests; just check the suffix contract.
        assert!(state_dir().ends_with("battlestation-ws"));
    }

    #[test]
    fn ancestors_include_self_and_parent() {
        let (pids, _harness) = ancestor_chain("claude");
        assert_eq!(pids.first().copied(), Some(std::process::id() as i64));
        assert!(pids.contains(&(std::os::unix::process::parent_id() as i64)));
    }

    #[test]
    fn ancestor_kind_match_is_exact_with_truncation() {
        // The test binary's own comm is the crate's test-bin name, never a
        // harness kind — an unrelated kind must find no harness ancestor...
        let (_, none) = ancestor_chain("no-such-harness-kind");
        assert_eq!(none, None);
        // ...while a kind that IS an ancestor's comm matches: walk our real
        // chain and reuse the first ancestor's comm as the kind.
        let parent = std::os::unix::process::parent_id() as i64;
        let comm = std::fs::read_to_string(format!("/proc/{parent}/comm")).unwrap();
        let comm = comm.trim_end_matches('\n');
        let (_, found) = ancestor_chain(comm);
        assert_eq!(found, Some(parent));
    }

    #[test]
    fn daemon_cmdline_is_the_app_server() {
        assert!(is_daemon_cmdline(
            "/home/x/.codex/packages/app-server-daemon/releases/0.1/bin/codex app-server --listen"
        ));
        assert!(!is_daemon_cmdline("/home/x/.local/bin/codex resume"));
        assert!(!is_daemon_cmdline("/home/x/.local/bin/codex"));
    }

    #[test]
    fn tui_pick_needs_exactly_one_match() {
        let c = vec![
            (10, "/a".to_string()),
            (11, "/b".to_string()),
            (12, "/b".to_string()),
        ];
        assert_eq!(pick_tui(&c, "/a"), Some(10));
        assert_eq!(
            pick_tui(&c, "/b"),
            None,
            "two TUIs in one directory is ambiguous"
        );
        assert_eq!(pick_tui(&c, "/c"), None);
        assert_eq!(pick_tui(&c, ""), None);
    }

    #[test]
    fn ancestors_of_self_matches_ancestor_chain() {
        let (chain, _) = ancestor_chain("claude");
        assert_eq!(ancestors_of(std::process::id() as i64), chain);
    }

    #[test]
    fn comm_kind_match_is_exact_with_truncation() {
        assert!(comm_matches_kind("claude", "claude"));
        assert!(comm_matches_kind("codex", "codex"));
        // no prefix matching for short kinds (claude-* tooling must not match)
        assert!(!comm_matches_kind("claude-ws-statu", "claude"));
        assert!(!comm_matches_kind("clau", "claude"));
        // 15-char truncation rule: a >15-char kind matches its truncated comm
        let long = "a-very-long-harness-name";
        assert!(comm_matches_kind(&long[..15], long));
        assert!(!comm_matches_kind(&long[..14], long)); // not a comm truncation
        assert!(!comm_matches_kind("a-very-long-hXr", long)); // 15 chars, wrong
    }
}
