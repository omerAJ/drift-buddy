//! Asks a small model via `claude -p`, using the user's own Claude Code login.

use crate::config::Config;
use crate::{paths, proc};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Env var set on our own `claude -p` calls so our hooks inside them do nothing.
pub const CHILD_ENV: &str = "DRIFT_BUDDY_CHILD";

/// Env vars that tie a process to the parent Claude Code session. Our checks are separate sessions.
const PARENT_VARS: &[&str] = &[
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_PID",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PLUGIN_DATA",
    "CLAUDE_ENV_FILE",
];

/// Find the `claude` program: config first, then PATH, then the usual install spots.
pub fn find_claude(cfg: &Config) -> Option<PathBuf> {
    if !cfg.claude_path.is_empty() {
        let p = PathBuf::from(&cfg.claude_path);
        if p.is_file() {
            return Some(p);
        }
    }
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for n in names {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let home = paths::home_dir();
    let mut spots = vec![home.join(".local").join("bin"), home.join(".claude").join("local")];
    if !cfg!(windows) {
        spots.push(PathBuf::from("/opt/homebrew/bin"));
        spots.push(PathBuf::from("/usr/local/bin"));
    }
    for dir in spots {
        for n in names {
            let p = dir.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Drop the env vars that tie a child to the Claude Code session it was started from.
pub fn scrub(cmd: &mut Command) {
    for v in PARENT_VARS {
        cmd.env_remove(v);
    }
    proc::no_window(cmd);
}

/// Run a `claude` CLI command (like `plugin install`) and return its output.
pub fn run_cli(cfg: &Config, args: &[&str]) -> Result<String, String> {
    let claude = find_claude(cfg).ok_or("couldn't find the claude command")?;
    let mut cmd = Command::new(claude);
    cmd.args(args).env(CHILD_ENV, "1").stdin(Stdio::null());
    scrub(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        Ok(text)
    } else {
        Err(crate::text::clip(&crate::text::one_line(&text), 200))
    }
}

/// Run one structured question. Returns the `structured_output` object.
pub fn ask(cfg: &Config, prompt: &str, schema: &Value) -> Result<Value, String> {
    let claude = find_claude(cfg).ok_or("couldn't find the claude command")?;
    let work = paths::home().join("work");
    let _ = std::fs::create_dir_all(&work);

    let mut cmd = Command::new(&claude);
    let schema_text = schema.to_string();
    let budget = format!("{:.2}", cfg.max_budget_usd);
    cmd.args(["-p", "--model", cfg.model.as_str(), "--output-format", "json"])
        .args(["--json-schema", schema_text.as_str()])
        .args(["--no-session-persistence", "--tools", "", "--strict-mcp-config", "--disable-slash-commands"])
        .args(["--settings", r#"{"disableAllHooks":true}"#])
        .args(["--max-budget-usd", budget.as_str()])
        .current_dir(&work)
        .env(CHILD_ENV, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    scrub(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| format!("couldn't start claude: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(prompt.as_bytes());
    }
    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });

    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("claude took too long".into());
            }
        }
    }
    let out = reader.join().unwrap_or_default();
    let v: Value = serde_json::from_str(out.trim()).map_err(|_| format!("claude said: {}", crate::text::clip(out.trim(), 200)))?;
    if v.get("is_error").and_then(Value::as_bool) == Some(true) {
        let msg = v.get("result").and_then(Value::as_str).unwrap_or("unknown error");
        return Err(format!("claude error: {}", crate::text::clip(msg, 200)));
    }
    if let Some(so) = v.get("structured_output").filter(|s| s.is_object()) {
        return Ok(so.clone());
    }
    // Fall back to parsing the text result.
    v.get("result")
        .and_then(Value::as_str)
        .and_then(|r| serde_json::from_str::<Value>(r.trim()).ok())
        .filter(|r| r.is_object())
        .ok_or_else(|| "claude gave no structured answer".into())
}
