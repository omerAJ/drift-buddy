//! Small text helpers.

/// Cut to at most `max` chars, adding "…" when cut.
pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

/// Collapse whitespace and newlines into single spaces.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// File name from a path, for display.
pub fn base_name(p: &str) -> String {
    let p = p.trim_end_matches(['/', '\\']);
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

/// Find Claude's recap ("🫧 doing: … / 🫧 why: …") in a reply. Takes the last one.
pub fn parse_recap(text: &str) -> Option<(String, String)> {
    let mut doing = None;
    let mut why = None;
    for line in text.lines() {
        let l = line.trim().trim_start_matches(['*', '_', '>', '-', ' ']).trim();
        let Some(rest) = l.strip_prefix('🫧') else { continue };
        let rest = rest.trim().trim_start_matches(['*', '_']).trim();
        let lower = rest.to_lowercase();
        if let Some(v) = strip_label(rest, &lower, "doing") {
            doing = Some(v);
            why = None;
        } else if let Some(v) = strip_label(rest, &lower, "why") {
            why = Some(v);
        }
    }
    match (doing, why) {
        (Some(d), Some(w)) if !d.is_empty() => Some((d, w)),
        (Some(d), None) if !d.is_empty() => Some((d, String::new())),
        _ => None,
    }
}

fn strip_label(rest: &str, lower: &str, label: &str) -> Option<String> {
    if !lower.starts_with(label) {
        return None;
    }
    let after = &rest[label.len()..];
    let after = after.trim_start_matches(['*', '_']).trim_start();
    let after = after.strip_prefix(':').unwrap_or(after);
    let v = after.trim().trim_matches(['*', '_']).trim();
    Some(clip(&one_line(v), 200))
}

/// Find the last recap in a chunk of transcript JSONL (strings are JSON-escaped there).
pub fn parse_recap_in_transcript(tail: &str) -> Option<(String, String)> {
    let at = tail.rfind("🫧 doing:")?;
    let chunk = &tail[at..];
    // Unescape the common JSON escapes, enough to split lines.
    let chunk = chunk.replace("\\n", "\n").replace("\\\"", "\"");
    let end = chunk.find("\"").unwrap_or(chunk.len());
    parse_recap(&chunk[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recap_basic() {
        let t = "Done with the fix.\n\n🫧 doing: fixing the merge bug in sync.ts\n🫧 why: offline edits must merge cleanly";
        let (d, w) = parse_recap(t).unwrap();
        assert_eq!(d, "fixing the merge bug in sync.ts");
        assert_eq!(w, "offline edits must merge cleanly");
    }

    #[test]
    fn recap_markdown_and_case() {
        let t = "- 🫧 **Doing:** polishing toolbar\n- 🫧 **Why:** looks nicer";
        let (d, w) = parse_recap(t).unwrap();
        assert_eq!(d, "polishing toolbar");
        assert_eq!(w, "looks nicer");
    }

    #[test]
    fn recap_missing() {
        assert!(parse_recap("no recap here").is_none());
    }

    #[test]
    fn recap_in_transcript() {
        let t = r#"{"text":"ok\n\n🫧 doing: reading CRDT docs\n🫧 why: to pick a merge strategy"}"#;
        let (d, w) = parse_recap_in_transcript(t).unwrap();
        assert_eq!(d, "reading CRDT docs");
        assert_eq!(w, "to pick a merge strategy");
    }

    #[test]
    fn clip_works() {
        assert_eq!(clip("hello world", 6), "hello…");
        assert_eq!(clip("hi", 6), "hi");
        assert_eq!(base_name("C:\\a\\b\\Toolbar.tsx"), "Toolbar.tsx");
        assert_eq!(base_name("/x/y/"), "y");
    }
}
