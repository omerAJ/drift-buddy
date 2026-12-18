//! `<glyph> <mood> · <doing> → <why> · <one extra fact>`, coloured by mood.

use crate::model::{Mood, Session};
use crate::store::{self, now_ms};
use crate::text::clip;

const DIM: &str = "\x1b[38;2;179;177;194m";
const RESET: &str = "\x1b[0m";

fn paint(m: Mood, s: &str) -> String {
    let (r, g, b) = m.rgb();
    format!("\x1b[38;2;{r};{g};{b}m{s}{RESET}")
}

fn idle(ms: i64) -> String {
    let m = ms / 60_000;
    if m < 60 { format!("{m}m") } else { format!("{}h", m / 60) }
}

/// Render for a session id. Never fails: worst case is a short grey line.
pub fn render_for(id: &str) -> String {
    if crate::Config::load().paused {
        return format!("{DIM}☾ buddy napping{RESET}");
    }
    match store::read_session(id) {
        Some(s) if s.detached => format!("{DIM}‖ buddy off here · /drift-buddy:attach{RESET}"),
        Some(s) => render(&s, now_ms()),
        None => format!("{DIM}? can't see this session yet · start a new one{RESET}"),
    }
}

pub fn render(s: &Session, now: i64) -> String {
    let mood = s.display_mood(now);
    let head = paint(mood, &format!("{} {}", mood.glyph(), mood.short()));
    let goal = s.goal.as_ref().map(|g| g.text.as_str()).unwrap_or("");

    if mood == Mood::Asleep {
        let mut out = format!("{head}{DIM} · idle {}", idle(now - s.last_event_at));
        if !goal.is_empty() {
            out += &format!(" · goal: {}", clip(goal, 40));
        }
        return out + RESET;
    }
    if mood == Mood::Unknown {
        return format!("{head}{DIM} · hooks went quiet · try a new session{RESET}");
    }
    if s.goal.is_none() {
        let what = if s.turns == 0 { "say hi, I'll draft the goal" } else { "drafting the goal…" };
        return format!("{}{DIM} · {what}{RESET}", paint(Mood::OnGoal, "✓ buddy"));
    }

    let (doing, why) = match (&s.verdict, &s.recap) {
        (Some(v), _) if !v.doing.is_empty() => (v.doing.clone(), v.why.clone()),
        (_, Some(r)) => (r.doing.clone(), r.why.clone()),
        _ => (String::new(), String::new()),
    };
    let mut parts = vec![head];
    if doing.is_empty() {
        parts.push(format!("goal: {}", clip(goal, 48)));
    } else if why.is_empty() {
        parts.push(clip(&doing, 40));
    } else {
        parts.push(format!("{} → {}", clip(&doing, 36), clip(&why, 40)));
    }

    let extra = if s.steer_pending() {
        Some("steer waiting".to_string())
    } else if matches!(&s.steer, Some(st) if st.rechecked_at.is_none() && st.delivered_at.is_some()) {
        Some("steer delivered".to_string())
    } else {
        match mood {
            Mood::OnGoal => {
                let (ok, n) = s.rules_ok();
                (n > 0).then(|| format!("rules {ok}/{n}"))
            }
            Mood::Exploring => (s.side_quest_turns > 0).then(|| format!("side quest {}t", s.side_quest_turns)),
            Mood::Drifting => Some("steer in buddy".into()),
            Mood::Lost => Some(match s.broken_rule() {
                Some(r) => format!("breaks \u{201c}{}\u{201d}", clip(&r.text, 30)),
                None => "steer in buddy".into(),
            }),
            _ => None,
        }
    };
    if let Some(e) = extra {
        parts.push(e);
    }
    let sep = format!("{DIM} · ");
    let mut out = parts.remove(0);
    for p in parts {
        out += &sep;
        out += &p;
    }
    out + RESET
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Goal, Rule, RuleStatus, Verdict};

    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut esc = false;
        for c in s.chars() {
            if c == '\x1b' {
                esc = true;
            } else if esc {
                if c == 'm' {
                    esc = false;
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn lines() {
        let now = 10_000_000;
        let mut s = Session {
            last_event_at: now,
            busy: true,
            goal: Some(Goal { text: "Ship offline sync for the notes app by Friday".into(), ..Default::default() }),
            rules: vec![Rule { text: "Use Bun".into(), status: RuleStatus::Ok }],
            mood: Mood::OnGoal,
            verdict: Some(Verdict { doing: "merge bug in sync.ts".into(), why: "step 3 of 5".into(), ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(strip(&render(&s, now)), "✓ on goal · merge bug in sync.ts → step 3 of 5 · rules 1/1");
        s.mood = Mood::Drifting;
        assert!(strip(&render(&s, now)).starts_with("~ drifting · "));
        s.mood = Mood::Lost;
        s.rules[0].status = RuleStatus::Broken;
        assert!(strip(&render(&s, now)).ends_with("breaks \u{201c}Use Bun\u{201d}"));
        s.busy = false;
        let later = now + 42 * 60_000;
        assert_eq!(strip(&render(&s, later)), "z asleep · idle 42m · goal: Ship offline sync for the notes app by…");
    }
}
