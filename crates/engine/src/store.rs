//! Atomic JSON state with a per-session lock. Readers never lock; writers lock, then write-and-rename.

use crate::model::Session;
use crate::paths;
use serde::{de::DeserializeOwned, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Write to a temp file, then rename over the target. Readers see the old or the new file, never half.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.flush()?;
    }
    let mut last = None;
    for _ in 0..20 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(last.unwrap_or_else(|| io::Error::other("rename failed")))
}

pub fn write_json<T: Serialize>(path: &Path, v: &T) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(v).map_err(io::Error::other)?;
    write_atomic(path, &bytes)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Append one JSON line. Small appends are atomic enough for a log.
pub fn append_jsonl<T: Serialize>(path: &Path, v: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_vec(v).map_err(io::Error::other)?;
    line.push(b'\n');
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(&line)
}

/// An exclusive lock on a file, released on drop.
pub struct Lock(#[allow(dead_code)] File);

pub fn lock(path: &Path, wait: Duration) -> io::Result<Lock> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path)?;
    let deadline = Instant::now() + wait;
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Lock(f)),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(io::Error::new(io::ErrorKind::WouldBlock, "busy"))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// Try once; `None` if someone else holds it.
pub fn try_lock(path: &Path) -> Option<Lock> {
    lock(path, Duration::ZERO).ok()
}

fn state_path(id: &str) -> PathBuf {
    paths::session_dir(id).join("state.json")
}

pub fn read_session(id: &str) -> Option<Session> {
    read_json(&state_path(id))
}

/// Lock, read (or start fresh), change, write. Gives up after ~2s rather than ever hanging a hook.
pub fn update_session<R>(id: &str, f: impl FnOnce(&mut Session) -> R) -> io::Result<R> {
    let dir = paths::session_dir(id);
    let _l = lock(&dir.join(".lock"), Duration::from_millis(2000))?;
    let path = dir.join("state.json");
    let mut s: Session = read_json(&path).unwrap_or_default();
    if s.id.is_empty() {
        s.id = id.to_string();
        s.started_at = now_ms();
        s.last_event_at = s.started_at;
    }
    let r = f(&mut s);
    write_json(&path, &s)?;
    Ok(r)
}

/// Every session we know about, newest activity first.
pub fn list_sessions() -> Vec<Session> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(paths::sessions_dir()) {
        for e in rd.flatten() {
            if let Some(s) = read_json::<Session>(&e.path().join("state.json")) {
                if !s.id.is_empty() {
                    out.push(s);
                }
            }
        }
    }
    out.sort_by(|a, b| b.last_event_at.cmp(&a.last_event_at));
    out
}

/// A chat whose Claude Code process we never saw counts as open this long after its last event.
pub const NO_PROCESS_OPEN_MS: i64 = 60 * 60 * 1000;

/// Chats that are open right now, newest activity first: not ended, their Claude Code process still
/// running, and the latest chat in that process (after /clear or /resume, the old one is gone).
/// A chat comes back when it's resumed: its next SessionStart reopens it.
pub fn open_sessions() -> Vec<Session> {
    let now = now_ms();
    let mut seen = std::collections::HashMap::new();
    let running: Vec<Session> = list_sessions()
        .into_iter()
        .filter(|s| {
            let alive = s.claude.and_then(|c| *seen.entry(c).or_insert_with(|| crate::proc::alive(&c)));
            alive.unwrap_or(!s.ended && now - s.last_event_at < NO_PROCESS_OPEN_MS)
        })
        .collect();
    // Ended chats count here too, so an older chat in the same terminal never pops back up.
    let mut newest = std::collections::HashMap::new();
    for s in &running {
        if let Some(c) = s.claude {
            let key = (s.attached_at, s.last_event_at);
            let e = newest.entry(c).or_insert(key);
            if key > *e {
                *e = key;
            }
        }
    }
    running
        .into_iter()
        .filter(|s| !s.ended)
        .filter(|s| s.claude.map(|c| newest.get(&c) == Some(&(s.attached_at, s.last_event_at))).unwrap_or(true))
        .collect()
}

pub fn forget_session(id: &str) -> io::Result<()> {
    let dir = paths::session_dir(id);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

/// Drop sessions idle for more than `days`.
pub fn prune(days: i64) {
    let cutoff = now_ms() - days * 24 * 3600 * 1000;
    for s in list_sessions() {
        if s.last_event_at < cutoff {
            let _ = forget_session(&s.id);
        }
    }
}

pub fn session_log(id: &str) -> PathBuf {
    paths::session_dir(id).join("log.jsonl")
}

/// Errors go to a small log file, never to Claude Code.
pub fn log_error(what: &str, err: &dyn std::fmt::Display) {
    let path = paths::log_file();
    if let Ok(m) = fs::metadata(&path) {
        if m.len() > 256 * 1024 {
            let _ = fs::remove_file(&path);
        }
    }
    let _ = fs::create_dir_all(paths::home());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {what}: {err}", now_ms());
    }
}
