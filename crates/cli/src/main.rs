//! `drift`: the tiny program Claude Code runs for Drift Buddy's hooks and status line.

mod setup;

use drift_engine::{check, hooks, llm, statusline, steer, store, Config};
use std::io::Read;

const HELP: &str = "🫧 drift: Drift Buddy's little helper

  drift setup        install the status line and open the buddy
  drift open         open the buddy window
  drift status       how every session is doing
  drift steer <session> <note>   send a steer without the window
  drift pause        turn the buddy off (no recaps, no checks)
  drift resume       turn it back on
  drift uninstall    remove the status line and buddy data

Claude Code runs these for you:
  drift hook [--bg]  hook entry point
  drift statusline   status line";

fn main() {
    // Never let a panic print into Claude Code.
    std::panic::set_hook(Box::new(|info| store::log_error("panic", &info.to_string())));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let code = match cmd {
        "hook" => {
            run_hook(args.iter().any(|a| a == "--bg"));
            0
        }
        "statusline" => {
            run_statusline();
            0
        }
        "setup" => setup::setup(&args[1..]),
        "uninstall" => setup::uninstall(&args[1..]),
        "selftest" => setup::selftest(),
        "open" => match hooks::open_window() {
            Ok(true) => {
                let _ = Config::update(|c| c.window_quit_at = None);
                println!("🫧 Buddy's up.");
                0
            }
            Ok(false) => {
                println!("🫧 Buddy's already open.");
                0
            }
            Err(e) => {
                println!("Couldn't open the window ({e}). Run `drift setup` to reinstall it.");
                1
            }
        },
        "status" => {
            status();
            0
        }
        "steer" => cli_steer(&args[1..]),
        "pause" | "resume" => match Config::set_paused(cmd == "pause") {
            Ok(_) if cmd == "pause" => {
                println!("🫧 Paused. No recaps, no checks. `drift resume` wakes me.");
                0
            }
            Ok(_) => {
                println!("🫧 Back on. Watching for drift again.");
                0
            }
            Err(e) => {
                println!("Couldn't save that ({e}). Try again.");
                1
            }
        },
        "check" => match args.get(1) {
            Some(id) => match check::check(id, &Config::load()) {
                Ok(()) => {
                    println!("{}", statusline::render_for(id));
                    0
                }
                Err(e) => {
                    println!("Check failed: {e}");
                    1
                }
            },
            None => {
                println!("Which session? Try `drift status` for ids.");
                1
            }
        },
        "version" | "--version" | "-V" => {
            println!("drift {}", env!("CARGO_PKG_VERSION"));
            0
        }
        _ => {
            println!("{HELP}");
            if cmd.is_empty() || cmd == "help" || cmd == "--help" || cmd == "-h" { 0 } else { 1 }
        }
    };
    std::process::exit(code);
}

fn read_stdin() -> String {
    let mut s = String::new();
    let _ = std::io::stdin().take(64 * 1024 * 1024).read_to_string(&mut s);
    s
}

/// Hooks always exit 0 and print only what Claude Code should read.
fn run_hook(bg: bool) {
    if std::env::var_os(llm::CHILD_ENV).is_some() {
        return; // our own `claude -p` check: stay out of it
    }
    let raw = read_stdin();
    let r = std::panic::catch_unwind(|| {
        let Ok(inp) = serde_json::from_str::<hooks::HookInput>(&raw) else { return };
        let cfg = Config::load();
        if bg {
            hooks::handle_bg(&inp, &cfg);
        } else if let Some(out) = hooks::handle_sync(&inp, &cfg) {
            println!("{out}");
        }
    });
    if r.is_err() {
        store::log_error("hook", &"panicked");
    }
}

fn run_statusline() {
    let raw = read_stdin();
    let line = std::panic::catch_unwind(|| {
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
        let id = v.get("session_id").and_then(|x| x.as_str()).unwrap_or("");
        statusline::render_for(id)
    })
    .unwrap_or_else(|_| "🫧".into());
    println!("{line}");
}

fn status() {
    let sessions = store::list_sessions();
    if sessions.is_empty() {
        println!("🫧 No sessions yet. Start Claude Code and say hi.");
        return;
    }
    for s in sessions.iter().take(20) {
        println!("{:<18} {}  ({})", drift_engine::text::clip(&s.name, 18), statusline::render(s, store::now_ms()), s.id);
    }
}

fn cli_steer(args: &[String]) -> i32 {
    let (Some(who), true) = (args.first(), args.len() >= 2) else {
        println!("Usage: drift steer <session name or id> <your note>");
        return 1;
    };
    let note = args[1..].join(" ");
    let sessions = store::list_sessions();
    let hit = sessions.iter().find(|s| s.id == *who || s.id.starts_with(who.as_str())).or_else(|| sessions.iter().find(|s| s.name == *who));
    let Some(s) = hit else {
        println!("No session called \"{who}\". Try `drift status`.");
        return 1;
    };
    match steer::send(&s.id, &note) {
        Ok(()) if s.busy => {
            println!("🫧 Sent. It reaches Claude after its next step.");
            0
        }
        Ok(()) => {
            println!("🫧 Sent. Claude's idle, so it goes in with your next message.");
            0
        }
        Err(e) => {
            println!("Couldn't save the steer ({e}). Try again.");
            1
        }
    }
}
