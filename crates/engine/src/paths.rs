//! Where things live.

use std::path::PathBuf;

/// App data: %LOCALAPPDATA%\drift-buddy, ~/Library/Application Support/drift-buddy, ~/.local/share/drift-buddy.
/// `DRIFT_BUDDY_HOME` overrides it (tests, self-test).
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("DRIFT_BUDDY_HOME") {
        return PathBuf::from(h);
    }
    data_dir().join("drift-buddy")
}

pub fn home_dir() -> PathBuf {
    std::env::home_dir().unwrap_or_else(std::env::temp_dir)
}

/// The OS's standard per-user app data folder.
fn data_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("LOCALAPPDATA").unwrap_or_else(|| home_dir().join("AppData").join("Local"))
    } else if cfg!(target_os = "macos") {
        home_dir().join("Library").join("Application Support")
    } else {
        env("XDG_DATA_HOME").unwrap_or_else(|| home_dir().join(".local").join("share"))
    }
}

pub fn sessions_dir() -> PathBuf {
    home().join("sessions")
}

pub fn session_dir(id: &str) -> PathBuf {
    sessions_dir().join(safe_id(id))
}

pub fn config_file() -> PathBuf {
    home().join("config.json")
}

pub fn log_file() -> PathBuf {
    home().join("drift.log")
}

pub fn app_lock_file() -> PathBuf {
    home().join("app.lock")
}

/// Claude Code's config folder (~/.claude, or CLAUDE_CONFIG_DIR).
pub fn claude_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    home_dir().join(".claude")
}

/// `${CLAUDE_PLUGIN_DATA}` for drift-buddy@drift-buddy. The hooks run binaries from its bin folder.
pub fn plugin_data_dir() -> PathBuf {
    claude_dir().join("plugins").join("data").join("drift-buddy-drift-buddy")
}

pub fn plugin_bin_dir() -> PathBuf {
    plugin_data_dir().join("bin")
}

pub fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// Keep session ids safe as folder names.
pub fn safe_id(id: &str) -> String {
    let s: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .take(80)
        .collect();
    if s.is_empty() { "unknown".into() } else { s }
}
