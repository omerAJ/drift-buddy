//! The buddy's view of one Claude Code session.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How the session is doing. `Asleep` and `Unknown` are derived from time, never stored by a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    #[default]
    OnGoal,
    Exploring,
    Drifting,
    Lost,
    Asleep,
    Unknown,
}

impl Mood {
    pub fn word(self) -> &'static str {
        match self {
            Mood::OnGoal => "On goal",
            Mood::Exploring => "Exploring",
            Mood::Drifting => "Drifting",
            Mood::Lost => "Lost the plot",
            Mood::Asleep => "Asleep",
            Mood::Unknown => "Can't see",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Mood::OnGoal => "on goal",
            Mood::Exploring => "exploring",
            Mood::Drifting => "drifting",
            Mood::Lost => "lost",
            Mood::Asleep => "asleep",
            Mood::Unknown => "can't see",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Mood::OnGoal => "✓",
            Mood::Exploring => "↗",
            Mood::Drifting => "~",
            Mood::Lost => "✗",
            Mood::Asleep => "z",
            Mood::Unknown => "?",
        }
    }
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Mood::OnGoal => (0x7C, 0xE0, 0xB5),
            Mood::Exploring => (0x8A, 0xB4, 0xFF),
            Mood::Drifting => (0xFF, 0xB5, 0x47),
            Mood::Lost => (0xFF, 0x7A, 0x7A),
            Mood::Asleep | Mood::Unknown => (0x8A, 0x88, 0x9C),
        }
    }
    pub fn needs_you(self) -> bool {
        matches!(self, Mood::Drifting | Mood::Lost)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Goal {
    pub text: String,
    pub done_when: String,
    /// Locked goals only change when the human edits them.
    pub locked: bool,
    pub version: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RuleStatus {
    #[default]
    Ok,
    Fuzzy,
    Broken,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Rule {
    /// The human's exact words.
    pub text: String,
    pub status: RuleStatus,
}

/// Claude's own two-line take, written from memory.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Recap {
    pub doing: String,
    pub why: String,
    pub at: i64,
    pub turn: u32,
}

/// The raw result of one drift check, before the "two in a row" rule.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Verdict {
    pub mood: Mood,
    /// "sure", "fairly sure" or "unsure".
    pub sure: String,
    /// Short: "toolbar spacing".
    pub doing: String,
    /// Short: "no link to goal".
    pub why: String,
    /// One kind sentence about Claude.
    pub note: String,
    /// Evidence line: "edited Toolbar.tsx ×4 · no sync files".
    pub seen: String,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Steer {
    pub id: String,
    pub note: String,
    pub sent_at: i64,
    pub delivered_at: Option<i64>,
    /// "after a tool call", "with your message", "as it wrapped up".
    pub delivered_via: Option<String>,
    pub rechecked_at: Option<i64>,
    pub mood_after: Option<Mood>,
}

/// What hooks saw Claude touch since the last check.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Seen {
    pub edits: BTreeMap<String, u32>,
    pub reads: u32,
    pub commands: Vec<String>,
    pub other_tools: BTreeMap<String, u32>,
    pub tool_calls: u32,
}

impl Seen {
    pub fn is_empty(&self) -> bool {
        self.tool_calls == 0
    }

    /// Plain facts for the checker, e.g. "edited Toolbar.tsx ×4, sync.ts; read 6 files; ran: npm test".
    pub fn describe(&self) -> String {
        if self.is_empty() {
            return "nothing yet".into();
        }
        let mut parts = Vec::new();
        if !self.edits.is_empty() {
            let mut e: Vec<_> = self.edits.iter().collect();
            e.sort_by(|a, b| b.1.cmp(a.1));
            let list: Vec<String> = e
                .iter()
                .take(8)
                .map(|(f, n)| if **n > 1 { format!("{f} ×{n}") } else { f.to_string() })
                .collect();
            parts.push(format!("edited {}", list.join(", ")));
        }
        if self.reads > 0 {
            parts.push(format!("read or searched {} times", self.reads));
        }
        if !self.commands.is_empty() {
            parts.push(format!("ran: {}", self.commands.join(" | ")));
        }
        if !self.other_tools.is_empty() {
            let list: Vec<String> = self.other_tools.iter().map(|(t, n)| format!("{t} ×{n}")).collect();
            parts.push(format!("other tools: {}", list.join(", ")));
        }
        parts.join("; ")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Session {
    pub id: String,
    /// Project folder name, e.g. "auth-sync".
    pub name: String,
    pub title: String,
    pub cwd: String,
    pub transcript_path: String,
    pub started_at: i64,
    pub last_event_at: i64,
    pub ended: bool,
    /// The Claude Code process this chat runs in. When it exits, the chat is closed.
    pub claude: Option<crate::proc::ProcRef>,
    /// When this chat last became the one on screen in its terminal (start, /clear, resume).
    pub attached_at: i64,
    /// The human turned the buddy off for this session (/drift-buddy:detach).
    pub detached: bool,
    /// Claude is mid-turn (between a prompt and Stop).
    pub busy: bool,
    pub turns: u32,
    pub compactions: u32,
    /// Last few human messages, trimmed. Used to draft the goal and to spot pivots.
    pub recent_prompts: Vec<String>,

    pub goal: Option<Goal>,
    pub rules: Vec<Rule>,
    /// A suggested new goal after a clear pivot. Only the human can accept it.
    pub pivot: Option<String>,

    pub recap: Option<Recap>,
    pub recap_asked_turn: u32,
    /// Ask for a recap at the next chance (after compaction or a steer).
    pub recap_due: bool,
    /// We asked for a recap and the last reply didn't have one.
    pub recap_missed: bool,

    pub verdict: Option<Verdict>,
    pub mood: Mood,
    pub drift_streak: u32,
    pub side_quest_turns: u32,
    pub last_check_turn: u32,
    pub last_check_tools: u32,
    pub checked_at: Option<i64>,
    pub checking_since: Option<i64>,
    pub recheck_due: bool,
    /// Things the human marked "Not drift".
    pub not_drift: Vec<String>,

    pub steer: Option<Steer>,
    pub seen: Seen,
    /// Evidence shown in the card from the last check.
    pub seen_shown: String,
    pub total_tool_calls: u32,
}

pub const ASLEEP_AFTER_MS: i64 = 15 * 60 * 1000;
pub const UNKNOWN_AFTER_MS: i64 = 30 * 60 * 1000;
pub const CHECK_STALE_MS: i64 = 3 * 60 * 1000;

impl Session {
    /// The mood to show right now, folding in time (asleep / can't see).
    pub fn display_mood(&self, now: i64) -> Mood {
        let idle = now - self.last_event_at;
        if self.ended {
            return Mood::Asleep;
        }
        if self.busy && idle > UNKNOWN_AFTER_MS {
            return Mood::Unknown;
        }
        if !self.busy && idle > ASLEEP_AFTER_MS {
            return Mood::Asleep;
        }
        self.mood
    }

    pub fn is_checking(&self, now: i64) -> bool {
        matches!(self.checking_since, Some(t) if now - t < CHECK_STALE_MS)
    }

    pub fn steer_pending(&self) -> bool {
        matches!(&self.steer, Some(s) if s.delivered_at.is_none())
    }

    pub fn rules_ok(&self) -> (usize, usize) {
        let ok = self.rules.iter().filter(|r| r.status == RuleStatus::Ok).count();
        (ok, self.rules.len())
    }

    pub fn broken_rule(&self) -> Option<&Rule> {
        self.rules.iter().find(|r| r.status == RuleStatus::Broken)
    }

    pub fn remember_prompt(&mut self, prompt: &str) {
        let p = crate::text::clip(prompt.trim(), 800);
        if p.is_empty() {
            return;
        }
        self.recent_prompts.push(p);
        let n = self.recent_prompts.len();
        if n > 4 {
            self.recent_prompts.drain(0..n - 4);
        }
    }
}
