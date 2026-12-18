//! What the human can do from the window. Only the human changes a goal.

use crate::model::{Goal, Steer};
use crate::store::{self, now_ms};
use crate::text::{clip, one_line};
use serde_json::json;
use std::io;

/// Queue a steer. Hooks deliver it at the earliest point Claude Code allows.
pub fn send(id: &str, note: &str) -> io::Result<()> {
    let note = note.trim();
    if note.is_empty() {
        return Ok(());
    }
    let now = now_ms();
    store::update_session(id, |s| {
        s.steer = Some(Steer { id: format!("{now}"), note: clip(note, 2000), sent_at: now, ..Default::default() });
    })?;
    store::append_jsonl(&store::session_log(id), &json!({"at": now, "kind": "steer", "note": note}))
}

/// Take back a steer that hasn't gone in yet.
pub fn cancel(id: &str) -> io::Result<()> {
    store::update_session(id, |s| {
        if s.steer_pending() {
            s.steer = None;
        }
    })
}

/// "Looks right": lock the drafted goal.
pub fn confirm_goal(id: &str) -> io::Result<()> {
    store::update_session(id, |s| {
        if let Some(g) = s.goal.as_mut() {
            g.locked = true;
        }
    })
}

/// Edit the goal. With `tell_claude`, it goes in as a steer too.
pub fn edit_goal(id: &str, text: &str, done_when: &str, tell_claude: bool) -> io::Result<()> {
    let text = clip(&one_line(text), 140);
    let done = clip(&one_line(done_when), 160);
    if text.is_empty() {
        return Ok(());
    }
    let now = now_ms();
    store::update_session(id, |s| {
        let version = s.goal.as_ref().map(|g| g.version + 1).unwrap_or(1);
        s.goal = Some(Goal { text: text.clone(), done_when: done.clone(), locked: true, version });
        s.pivot = None;
        s.drift_streak = 0;
        if tell_claude {
            let mut note = format!("I updated the goal: {text}");
            if !done.is_empty() {
                note += &format!(" Done when: {done}");
            }
            s.steer = Some(Steer { id: format!("{now}"), note, sent_at: now, ..Default::default() });
        }
    })?;
    store::append_jsonl(&store::session_log(id), &json!({"at": now, "kind": "goal_edit", "goal": text, "done_when": done, "told_claude": tell_claude}))
}

/// Replace the rules with the human's list. A rule they kept keeps its status. With `tell_claude`
/// and a real change, it goes in as a steer (which lists the rules).
pub fn edit_rules(id: &str, rules: &[String], tell_claude: bool) -> io::Result<()> {
    let now = now_ms();
    let kept = store::update_session(id, |s| {
        let old = std::mem::take(&mut s.rules);
        for r in rules {
            crate::check::add_rule(s, r);
        }
        for r in s.rules.iter_mut() {
            if let Some(o) = old.iter().find(|o| o.text == r.text) {
                r.status = o.status;
            }
        }
        let changed = old.len() != s.rules.len() || old.iter().zip(&s.rules).any(|(a, b)| a.text != b.text);
        if tell_claude && changed {
            let note = if s.rules.is_empty() {
                "I dropped the rules I set earlier. Go by the goal alone.".to_string()
            } else {
                "I updated my rules (listed below). Keep to them from here on.".to_string()
            };
            s.steer = Some(Steer { id: format!("{now}"), note, sent_at: now, ..Default::default() });
        }
        s.rules.iter().map(|r| r.text.clone()).collect::<Vec<_>>()
    })?;
    store::append_jsonl(&store::session_log(id), &json!({"at": now, "kind": "rules_edit", "rules": kept, "told_claude": tell_claude}))
}

/// "New goal?" → yes.
pub fn accept_pivot(id: &str) -> io::Result<()> {
    let Some(s) = store::read_session(id) else { return Ok(()) };
    let Some(p) = s.pivot.clone() else { return Ok(()) };
    edit_goal(id, &p, "", false)
}

pub fn dismiss_pivot(id: &str) -> io::Result<()> {
    store::update_session(id, |s| s.pivot = None)
}
