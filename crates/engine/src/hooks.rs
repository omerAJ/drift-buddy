//! Claude Code hook handlers.
//!
//! `sync` runs inline and must be fast: it records what happened, delivers steers and asks for recaps.
//! `bg` runs as an async hook (Claude Code doesn't wait for it): drafts the goal and runs drift checks.
//! Neither ever blocks Claude or prints anything on failure.

use crate::check;
use crate::config::Config;
use crate::model::{Recap, Session};
use crate::store::{self, now_ms};
use crate::text::{base_name, clip, one_line, parse_recap, parse_recap_in_transcript};
use crate::{paths, proc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HookInput {
    pub session_id: String,
    pub transcript_path: String,
    pub cwd: String,
    pub hook_event_name: String,
    pub source: String,
    pub prompt: String,
    pub tool_name: String,
    pub tool_input: Value,
    pub stop_hook_active: bool,
    pub last_assistant_message: Option<String>,
    pub session_title: Option<String>,
}

pub const RECAP_LINES: &str = "🫧 doing: <what you're working on right now>\n🫧 why: <how that moves the user's goal forward>";

pub fn recap_ask() -> String {
    format!(
        "[Drift Buddy] At the very end of this reply, add these two short lines, written from memory (don't look anything up):\n{RECAP_LINES}"
    )
}

fn recap_ask_after_compact() -> String {
    format!(
        "[Drift Buddy] Context was just compacted. At the end of your next message to the user, add these two short lines, written from memory (don't look anything up):\n{RECAP_LINES}"
    )
}

fn recap_ask_midrun() -> String {
    format!(
        "[Drift Buddy] Long run. Next time you write to the user, end with these two short lines, written from memory (don't look anything up):\n{RECAP_LINES}"
    )
}

/// The steer as Claude sees it: the human's note, plus the goal and what drifted.
pub fn steer_text(s: &Session, note: &str) -> String {
    let mut t = format!("[Drift Buddy] A steer from the user, sent from their buddy window:\n\"{}\"\n", note.trim());
    if let Some(g) = &s.goal {
        t += &format!("\nTheir goal: {}", g.text);
        if !g.done_when.is_empty() {
            t += &format!("\nDone when: {}", g.done_when);
        }
    }
    if !s.rules.is_empty() {
        let r: Vec<String> = s.rules.iter().map(|r| format!("\"{}\"", r.text)).collect();
        t += &format!("\nTheir rules: {}", r.join("; "));
    }
    if let Some(v) = &s.verdict {
        if s.mood.needs_you() {
            t += &format!("\nWhat looked off: {} ({} → {})", v.note, v.doing, v.why);
        }
    }
    t += &format!("\n\nFollow the steer. At the end of your next message to the user, add:\n{RECAP_LINES}");
    t
}

fn touch(s: &mut Session, inp: &HookInput, now: i64) {
    s.last_event_at = now;
    s.ended = false;
    if !inp.cwd.is_empty() {
        s.cwd = inp.cwd.clone();
        s.name = base_name(&inp.cwd);
    }
    if !inp.transcript_path.is_empty() {
        s.transcript_path = inp.transcript_path.clone();
    }
    if let Some(t) = inp.session_title.as_deref().filter(|t| !t.trim().is_empty()) {
        s.title = clip(&one_line(t), 60);
    }
}

fn context(event: &str, text: String) -> String {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}}).to_string()
}

fn deliver_steer(s: &mut Session, via: &str, now: i64) -> Option<String> {
    let note = s.steer.as_ref().filter(|st| st.delivered_at.is_none())?.note.clone();
    let text = steer_text(s, &note);
    if let Some(st) = s.steer.as_mut() {
        st.delivered_at = Some(now);
        st.delivered_via = Some(via.into());
    }
    s.recheck_due = true;
    s.recap_asked_turn = s.turns;
    Some(text)
}

fn record_tool(s: &mut Session, tool: &str, input: &Value) {
    s.total_tool_calls += 1;
    s.seen.tool_calls += 1;
    let path = input.get("file_path").or_else(|| input.get("notebook_path")).and_then(Value::as_str);
    match tool {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            if let Some(p) = path {
                *s.seen.edits.entry(base_name(p)).or_insert(0) += 1;
            }
        }
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" => s.seen.reads += 1,
        "Bash" | "PowerShell" => {
            if let Some(c) = input.get("command").and_then(Value::as_str) {
                s.seen.commands.push(clip(&one_line(c), 60));
                let n = s.seen.commands.len();
                if n > 6 {
                    s.seen.commands.drain(0..n - 6);
                }
            }
        }
        other => {
            let short = other.rsplit("__").next().unwrap_or(other).to_string();
            *s.seen.other_tools.entry(short).or_insert(0) += 1;
        }
    }
}

/// `/drift-buddy:attach`, `detach`, `pause`, `resume`: done right here in the hook, so they're instant
/// and cost no tokens. Blocking the prompt shows the reason to the user and skips the model turn.
fn slash_command(inp: &HookInput, now: i64) -> Option<String> {
    let mut words = inp.prompt.trim().split_whitespace();
    let first = words.next()?.to_lowercase();
    let cmd = first.strip_prefix("/drift-buddy:")?;
    let arg = words.next().unwrap_or("").to_string();
    let id = inp.session_id.as_str();
    let model_msg;
    let said = match cmd {
        "model" => {
            model_msg = set_model(&arg).ok()?;
            model_msg.as_str()
        }
        "detach" => {
            store::update_session(id, |s| {
                touch(s, inp, now);
                s.detached = true;
                s.busy = false;
            })
            .ok()?;
            "🫧 Buddy detached from this session. /drift-buddy:attach brings it back."
        }
        "attach" => {
            store::update_session(id, |s| {
                touch(s, inp, now);
                s.detached = false;
                s.recap_due = true;
            })
            .ok()?;
            "🫧 Buddy's back on this session."
        }
        "open" => {
            let _ = Config::update(|c| c.window_quit_at = None);
            model_msg = match open_window() {
                Ok(true) => "🫧 Here I am.".to_string(),
                Ok(false) => "🫧 I'm already open. Look for me on your screen.".to_string(),
                Err(e) => format!("🫧 Couldn't open the window ({e}). Run `drift setup` to reinstall it."),
            };
            model_msg.as_str()
        }
        "pause" => {
            Config::set_paused(true).ok()?;
            "🫧 Napping everywhere: no recaps, no checks. /drift-buddy:resume wakes me."
        }
        "resume" => {
            Config::set_paused(false).ok()?;
            "🫧 Awake. Watching for drift again."
        }
        _ => return None,
    };
    Some(
        json!({
            "decision": "block",
            "reason": said,
            "hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "suppressOriginalPrompt": true}
        })
        .to_string(),
    )
}

/// Show or change the model used for drafts and checks. Any `claude --model` name works.
pub fn set_model(name: &str) -> std::io::Result<String> {
    let name = name.trim();
    if name.is_empty() {
        let m = Config::load().model;
        return Ok(format!("🫧 Checks use {m}. Change it with /drift-buddy:model <name> (haiku, sonnet, opus…)."));
    }
    let ok = !name.is_empty() && name.len() <= 80 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-._[]:@".contains(c));
    if !ok {
        return Ok(format!("🫧 \"{name}\" doesn't look like a model name. Try haiku, sonnet or opus."));
    }
    Config::update(|c| c.model = name.to_string())?;
    Ok(format!("🫧 Checks now use {name}."))
}

/// Async-rewake hook started when Claude stops: waits while Claude is idle, and if a steer
/// arrives it wakes Claude with it right away (exit 2 + stderr, per the hooks docs).
/// Returns the steer text to wake with, or None once Claude is busy again or the session ends.
pub fn wait_for_steer(inp: &HookInput) -> Option<String> {
    use std::time::{Duration, Instant};
    let id = inp.session_id.as_str();
    if id.is_empty() {
        return None;
    }
    let dir = paths::session_dir(id);
    // One listener per session; a newer one replaces an older one.
    std::thread::sleep(Duration::from_millis(800));
    let _listening = store::lock(&dir.join(".listen.lock"), Duration::from_secs(5)).ok()?;
    let base = store::read_session(id)?;
    let deadline = Instant::now() + Duration::from_secs(12 * 3600);
    let mut ticks = 0u32;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(500));
        let s = store::read_session(id)?;
        // Its terminal was closed: nobody left to wake.
        ticks += 1;
        if ticks % 10 == 0 && s.claude.and_then(|c| proc::alive(&c)) == Some(false) {
            return None;
        }
        if s.ended || s.detached || s.turns != base.turns || s.total_tool_calls != base.total_tool_calls {
            return None; // Claude moved on: the inline hooks take it from here
        }
        if s.steer_pending() {
            return store::update_session(id, |s| deliver_steer(s, "right away", now_ms())).ok().flatten();
        }
    }
    None
}

/// Is someone listening to wake this idle session?
pub fn listening(id: &str) -> bool {
    store::try_lock(&paths::session_dir(id).join(".listen.lock")).is_none()
}

/// Inline hook. Returns what to print on stdout, if anything.
pub fn handle_sync(inp: &HookInput, cfg: &Config) -> Option<String> {
    if inp.session_id.is_empty() {
        return None;
    }
    let now = now_ms();
    let id = inp.session_id.as_str();
    let ev = inp.hook_event_name.as_str();
    let every = cfg.recap_every.max(1);
    if ev == "UserPromptSubmit" {
        if let Some(out) = slash_command(inp, now) {
            return Some(out);
        }
    }
    // Which Claude Code process this chat lives in: found at start, and again if that one is gone
    // (the chat was resumed in another terminal). It's how the window knows a chat was closed.
    let claude = match store::read_session(id).and_then(|s| s.claude) {
        Some(c) if ev != "SessionStart" && proc::alive(&c) != Some(false) => None,
        _ => proc::claude_process(),
    };
    let r = store::update_session(id, |s| -> Option<String> {
        touch(s, inp, now);
        if let Some(c) = claude {
            s.claude = Some(c);
        }
        if ev == "SessionStart" {
            s.attached_at = now;
        }
        if s.detached {
            if ev == "SessionEnd" {
                s.ended = true;
            }
            s.busy = ev == "UserPromptSubmit" || ev == "PostToolUse";
            return None;
        }
        match ev {
            "SessionStart" => {
                if inp.source == "compact" {
                    s.compactions += 1;
                    if let Some(g) = s.goal.as_mut() {
                        g.locked = true;
                    }
                    if cfg.paused {
                        return None;
                    }
                    s.recap_asked_turn = s.turns;
                    s.recap_due = false;
                    return Some(context(ev, recap_ask_after_compact()));
                }
                if inp.source == "startup" || inp.source == "clear" {
                    s.busy = false;
                }
                None
            }
            "UserPromptSubmit" => {
                s.turns += 1;
                s.busy = true;
                s.remember_prompt(&inp.prompt);
                if s.turns >= 10 {
                    if let Some(g) = s.goal.as_mut() {
                        g.locked = true;
                    }
                }
                if let Some(t) = deliver_steer(s, "with your message", now) {
                    return Some(context(ev, t));
                }
                let due = !cfg.paused && (s.recap_due || (s.turns >= 2 && s.turns.saturating_sub(s.recap_asked_turn) >= every)
                    || (s.turns >= 2 && s.recap_asked_turn == 0));
                if due {
                    s.recap_due = false;
                    s.recap_asked_turn = s.turns;
                    return Some(context(ev, recap_ask()));
                }
                None
            }
            "PostToolUse" => {
                s.busy = true;
                record_tool(s, &inp.tool_name, &inp.tool_input);
                if let Some(t) = deliver_steer(s, "after a tool call", now) {
                    return Some(context(ev, t));
                }
                let n = cfg.check_every_tools.max(10);
                if !cfg.paused && s.goal.is_some() && s.total_tool_calls % n == n / 2 {
                    return Some(context(ev, recap_ask_midrun()));
                }
                None
            }
            "Stop" => {
                if !inp.stop_hook_active {
                    if let Some(t) = deliver_steer(s, "as it wrapped up", now) {
                        return Some(json!({"decision": "block", "reason": t}).to_string());
                    }
                }
                s.busy = false;
                None
            }
            "SessionEnd" => {
                s.ended = true;
                s.busy = false;
                None
            }
            // The turn ended on an API error: Claude is idle.
            "StopFailure" => {
                s.busy = false;
                None
            }
            _ => None,
        }
    });
    match r {
        Ok(out) => out,
        Err(e) => {
            store::log_error("hook", &e);
            None
        }
    }
}

/// Cheap test, run inline by the async hook: is there slow work worth starting a worker for?
pub fn bg_has_work(inp: &HookInput, cfg: &Config) -> bool {
    if inp.session_id.is_empty() || (cfg.paused && inp.hook_event_name != "SessionStart") {
        return false;
    }
    if inp.hook_event_name != "SessionStart" && store::read_session(&inp.session_id).map(|s| s.detached).unwrap_or(false) {
        return false;
    }
    match inp.hook_event_name.as_str() {
        "SessionStart" | "Stop" => true,
        "UserPromptSubmit" => {
            store::read_session(&inp.session_id).map(|s| s.goal.is_none()).unwrap_or(true)
                || check::might_add_rule_or_pivot(&inp.prompt)
        }
        "PostToolUse" => match store::read_session(&inp.session_id) {
            Some(s) => {
                s.goal.is_some()
                    && !s.is_checking(now_ms())
                    && s.total_tool_calls.saturating_sub(s.last_check_tools) >= cfg.check_every_tools.max(10)
            }
            None => false,
        },
        _ => false,
    }
}

/// Async hook: slow work. Prints nothing.
pub fn handle_bg(inp: &HookInput, cfg: &Config) {
    if inp.session_id.is_empty() {
        return;
    }
    if cfg.paused && inp.hook_event_name != "SessionStart" {
        return; // paused: no model calls
    }
    let id = inp.session_id.as_str();
    let res: Result<(), String> = match inp.hook_event_name.as_str() {
        "SessionStart" => {
            if inp.source == "startup" {
                store::prune(7);
            }
            maybe_open_window(cfg);
            Ok(())
        }
        "UserPromptSubmit" => {
            // Let the inline hook save the prompt first.
            std::thread::sleep(std::time::Duration::from_millis(300));
            match store::read_session(id) {
                Some(s) if s.goal.is_none() => check::draft_goal(id, cfg),
                Some(_) if check::might_add_rule_or_pivot(&inp.prompt) => check::update_from_message(id, cfg, &inp.prompt),
                _ => Ok(()),
            }
        }
        "Stop" => {
            // Let the inline hook deliver any steer first.
            std::thread::sleep(std::time::Duration::from_millis(300));
            let now = now_ms();
            let recap = inp.last_assistant_message.as_deref().and_then(parse_recap);
            let should = store::update_session(id, |s| {
                match recap {
                    Some((doing, why)) => {
                        s.recap = Some(Recap { doing, why, at: now, turn: s.turns });
                        s.recap_missed = false;
                    }
                    None if s.recap_asked_turn == s.turns && s.turns > 0 => s.recap_missed = true,
                    None => {}
                }
                let fresh = s.recap.as_ref().map(|r| r.at == now).unwrap_or(false);
                let delivering = s.steer.as_ref().and_then(|st| st.delivered_at).map(|d| now - d < 2000).unwrap_or(false);
                s.goal.is_some()
                    && !delivering
                    && (fresh || s.recheck_due || s.turns.saturating_sub(s.last_check_turn) >= cfg.recap_every.max(1))
            });
            match should {
                Ok(true) => check::check(id, cfg),
                Ok(false) => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
        "PostToolUse" => {
            let Some(s) = store::read_session(id) else { return };
            let n = cfg.check_every_tools.max(10);
            if s.goal.is_none() || s.is_checking(now_ms()) || s.total_tool_calls.saturating_sub(s.last_check_tools) < n {
                return;
            }
            if let Some((doing, why)) = read_transcript_tail(&s.transcript_path).as_deref().and_then(parse_recap_in_transcript) {
                let now = now_ms();
                let _ = store::update_session(id, |s| {
                    if s.recap.as_ref().map(|r| r.doing != doing).unwrap_or(true) {
                        s.recap = Some(Recap { doing, why, at: now, turn: s.turns });
                    }
                });
            }
            check::check(id, cfg)
        }
        _ => Ok(()),
    };
    if let Err(e) = res {
        store::log_error("check", &e);
    }
}

fn read_transcript_tail(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(64 * 1024);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// The window is open if it holds its lock.
pub fn window_running() -> bool {
    store::try_lock(&paths::app_lock_file()).is_none()
}

pub fn window_binary() -> Option<std::path::PathBuf> {
    let bin = paths::plugin_bin_dir();
    let p = if cfg!(target_os = "macos") { bin.join("Drift Buddy.app") } else { bin.join(paths::exe_name("drift-buddy")) };
    p.exists().then_some(p)
}

/// Open the window if it isn't open. Quietly does nothing if it can't.
pub fn open_window() -> Result<bool, String> {
    if window_running() {
        return Ok(false);
    }
    let app = window_binary().ok_or("the window isn't installed")?;
    if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("no display".into());
    }
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-g").arg(&app);
        c
    } else {
        std::process::Command::new(&app)
    };
    for v in ["CLAUDECODE", "CLAUDE_PROJECT_DIR", "CLAUDE_PLUGIN_ROOT", "CLAUDE_PLUGIN_DATA", "CLAUDE_ENV_FILE"] {
        cmd.env_remove(v);
    }
    proc::spawn_detached(&mut cmd).map_err(|e| e.to_string())?;
    Ok(true)
}

fn maybe_open_window(cfg: &Config) {
    if !cfg.open_window {
        return;
    }
    if let Some(q) = cfg.window_quit_at {
        if now_ms() - q < 12 * 3600 * 1000 {
            return;
        }
    }
    let _ = open_window();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Goal, Steer};

    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_home<F: FnOnce()>(f: F) {
        let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("drift-test-{}-{}", std::process::id(), now_ms()));
        std::env::set_var("DRIFT_BUDDY_HOME", &dir);
        f();
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn input(ev: &str) -> HookInput {
        HookInput { session_id: "s1".into(), hook_event_name: ev.into(), cwd: "/x/auth-sync".into(), ..Default::default() }
    }

    #[test]
    fn slash_commands_and_wake() {
        with_home(|| {
            let cfg = Config::default();
            let mut p = input("UserPromptSubmit");
            p.prompt = "/drift-buddy:detach".into();
            assert!(handle_sync(&p, &cfg).unwrap().contains("detached"));
            assert!(store::read_session("s1").unwrap().detached);
            p.prompt = "keep going".into();
            assert!(handle_sync(&p, &cfg).is_none());
            assert!(crate::statusline::render_for("s1").contains("off here"));
            p.prompt = "/drift-buddy:attach".into();
            assert!(handle_sync(&p, &cfg).unwrap().contains("back"));
            p.prompt = "/drift-buddy:model sonnet".into();
            assert!(handle_sync(&p, &cfg).unwrap().contains("sonnet"));
            assert_eq!(Config::load().model, "sonnet");
            p.prompt = "/pause".into(); // other plugins' commands are left alone
            assert!(handle_sync(&p, &cfg).map(|o| !o.contains("block")).unwrap_or(true));

            // Idle session: a steer wakes Claude right away.
            let t = std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                store::update_session("s1", |s| {
                    s.steer = Some(Steer { id: "w".into(), note: "Back to sync".into(), sent_at: 1, ..Default::default() });
                })
                .unwrap();
            });
            let woke = wait_for_steer(&input("Stop")).unwrap();
            t.join().unwrap();
            assert!(woke.contains("Back to sync"));
            assert_eq!(store::read_session("s1").unwrap().steer.unwrap().delivered_via.as_deref(), Some("right away"));
        });
    }

    fn start(id: &str, source: &str) {
        let mut i = input("SessionStart");
        i.session_id = id.into();
        i.source = source.into();
        handle_sync(&i, &Config::default());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    fn open_ids() -> Vec<String> {
        let mut v: Vec<String> = store::open_sessions().into_iter().map(|s| s.id).collect();
        v.sort();
        v
    }

    #[test]
    fn only_open_chats_show() {
        with_home(|| {
            start("a", "startup");
            let here = store::read_session("a").unwrap().claude.expect("finds the process running the hooks");
            assert_eq!(proc::alive(&here), Some(true));
            assert_eq!(open_ids(), ["a"]);

            // /clear: the old chat ends and a new one takes over the terminal.
            let mut end = input("SessionEnd");
            end.session_id = "a".into();
            handle_sync(&end, &Config::default());
            start("b", "clear");
            assert_eq!(open_ids(), ["b"]);

            // /resume back to the first chat, even with no SessionEnd for the second: one per terminal.
            start("a", "resume");
            assert_eq!(open_ids(), ["a"]);

            // The latest chat ends with nothing after it: the older one doesn't come back.
            handle_sync(&end, &Config::default());
            assert!(open_ids().is_empty());
            start("a", "resume");

            // A chat whose terminal was closed, and one from before we tracked processes.
            store::update_session("gone", |s| {
                s.claude = Some(proc::ProcRef { pid: here.pid, started: here.started.wrapping_add(1) });
            })
            .unwrap();
            store::update_session("old-recent", |_| {}).unwrap();
            store::update_session("old-stale", |s| s.last_event_at -= store::NO_PROCESS_OPEN_MS + 1).unwrap();
            assert_eq!(open_ids(), ["a", "old-recent"]);
        });
    }

    #[test]
    fn hook_flow() {
        with_home(|| {
            let cfg = Config::default();
            let mut i = input("SessionStart");
            i.source = "startup".into();
            assert!(handle_sync(&i, &cfg).is_none());
            let mut p = input("UserPromptSubmit");
            p.prompt = "Ship offline sync. Use Bun, not npm.".into();
            assert!(handle_sync(&p, &cfg).is_none()); // turn 1: no recap ask
            assert!(handle_sync(&p, &cfg).unwrap().contains("🫧 doing")); // turn 2: recap ask
            let s = store::read_session("s1").unwrap();
            assert_eq!(s.name, "auth-sync");
            assert_eq!(s.turns, 2);
            assert!(s.busy);

            let mut t = input("PostToolUse");
            t.tool_name = "Edit".into();
            t.tool_input = json!({"file_path": "/x/src/Toolbar.tsx"});
            handle_sync(&t, &cfg);
            handle_sync(&t, &cfg);
            let s = store::read_session("s1").unwrap();
            assert_eq!(s.seen.edits.get("Toolbar.tsx"), Some(&2));

            // A steer goes in after the next tool call.
            store::update_session("s1", |s| {
                s.goal = Some(Goal { text: "Ship offline sync".into(), ..Default::default() });
                s.steer = Some(Steer { id: "a".into(), note: "Back to the merge bug".into(), sent_at: 1, ..Default::default() });
            })
            .unwrap();
            let out = handle_sync(&t, &cfg).unwrap();
            assert!(out.contains("Back to the merge bug") && out.contains("Ship offline sync"));
            assert!(handle_sync(&t, &cfg).is_none());

            // A steer waiting when Claude stops keeps it going.
            store::update_session("s1", |s| {
                s.steer = Some(Steer { id: "b".into(), note: "Stop polishing".into(), sent_at: 2, ..Default::default() });
            })
            .unwrap();
            let out = handle_sync(&input("Stop"), &cfg).unwrap();
            assert!(out.contains("\"decision\":\"block\""));
            let s = store::read_session("s1").unwrap();
            assert_eq!(s.steer.unwrap().delivered_via.as_deref(), Some("as it wrapped up"));

            handle_sync(&input("SessionEnd"), &cfg);
            assert!(store::read_session("s1").unwrap().ended);

            let mut c = input("SessionStart");
            c.source = "compact".into();
            assert!(handle_sync(&c, &cfg).unwrap().contains("compacted"));
            let s = store::read_session("s1").unwrap();
            assert!(s.goal.unwrap().locked);
            assert_eq!(s.compactions, 1);
        });
    }
}
