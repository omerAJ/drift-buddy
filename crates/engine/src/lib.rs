//! Drift Buddy's engine: shared by the `drift` CLI (hooks, status line, setup) and the window.

pub mod check;
pub mod config;
pub mod hooks;
pub mod llm;
pub mod model;
pub mod paths;
pub mod proc;
pub mod statusline;
pub mod steer;
pub mod store;
pub mod text;

pub use config::Config;
pub use model::{Goal, Mood, Rule, RuleStatus, Session, Steer, Verdict};
