//! User settings, kept in config.json next to the session state.

use crate::{paths, store};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Model for drafts and checks (passed to `claude -p --model`).
    pub model: String,
    /// Full path to `claude`, found at setup. Empty means search PATH.
    pub claude_path: String,
    /// Ask Claude for its two-line recap every this many turns.
    pub recap_every: u32,
    /// In long autonomous runs, check after this many tool calls.
    pub check_every_tools: u32,
    /// Spend cap per check, in USD.
    pub max_budget_usd: f64,
    /// Open the window when a session starts, if it isn't open.
    pub open_window: bool,
    /// When the human last quit the window (we don't reopen it for a while after).
    pub window_quit_at: Option<i64>,
    /// Paused: no recap asks, no checks, no alerts. Steers you send still go in.
    pub paused: bool,
    /// The status line we replaced at setup, restored on uninstall.
    pub previous_status_line: Option<serde_json::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            model: "haiku".into(),
            claude_path: String::new(),
            recap_every: 4,
            check_every_tools: 40,
            max_budget_usd: 0.05,
            open_window: true,
            window_quit_at: None,
            paused: false,
            previous_status_line: None,
        }
    }
}

impl Config {
    pub fn load() -> Config {
        store::read_json(&paths::config_file()).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        store::write_json(&paths::config_file(), self)
    }

    /// Change and save under a lock, so the app and the CLI don't trample each other.
    pub fn update(f: impl FnOnce(&mut Config)) -> std::io::Result<Config> {
        let _l = store::lock(&paths::home().join(".config.lock"), std::time::Duration::from_secs(2))?;
        let mut c = Config::load();
        f(&mut c);
        c.save()?;
        Ok(c)
    }

    /// Turn the buddy off or on everywhere.
    pub fn set_paused(paused: bool) -> std::io::Result<Config> {
        Config::update(|c| c.paused = paused)
    }
}
