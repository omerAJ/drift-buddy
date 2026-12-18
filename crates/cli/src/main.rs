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
  drift detach <session>   buddy off for one session (or /drift-buddy:detach)
  drift attach <session>   and back on (or /drift-buddy:attach)
  drift model [name]       show or set the model for checks (default haiku)
  drift uninstall    remove the status line and buddy data

Claude Code runs these for you:
  drift hook [--bg|--wait]  hook entry point
  drift statusline   status line";

fn main() {
    // Never let a panic print into Claude Code.
    std::panic::set_hook(Box::new(|info| store::log_error("panic", &info.to_string())));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let code = match cmd {
        "hook" if args.iter().any(|a| a == "--wait") => run_wait(),
        "hook" => {
            run_hook(args.iter().any(|a| a == "--bg"));
            0
        }
        "attach" | "detach" => attach(cmd == "attach", &args[1..]),
        "model" => match hooks::set_model(args.get(1).map(String::as_str).unwrap_or("")) {
            Ok(msg) => {
                println!("{}", msg.replace("/drift-buddy:model <name>", "`drift model <name>`"));
                0
            }
            Err(e) => {
                println!("Couldn't save that ({e}). Try again.");
                1
            }
        },
        "work" => {
            if let Some(f) = args.get(1) {
                run_worker(f);
            }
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
                println!("🫧 Napping: no recaps, no checks. `drift resume` wakes me.");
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
            // Hand slow work to a detached worker, so it finishes even if Claude Code exits first.
            if hooks::bg_has_work(&inp, &cfg) && spawn_worker(&inp).is_err() {
                hooks::handle_bg(&inp, &cfg);
            }
        } else if let Some(out) = hooks::handle_sync(&inp, &cfg) {
            println!("{out}");
        }
    });
    if r.is_err() {
        store::log_error("hook", &"panicked");
    }
}

fn spawn_worker(inp: &hooks::HookInput) -> std::io::Result<()> {
    let dir = drift_engine::paths::home().join("work");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("job-{}-{}.json", std::process::id(), store::now_ms()));
    let mut job = inp.clone();
    job.tool_input = serde_json::Value::Null; // not needed, and can be big
    store::write_json(&file, &job)?;
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.arg("work").arg(&file);
    drift_engine::proc::spawn_detached(&mut cmd)
}

/// The detached half of an async hook.
fn run_worker(file: &str) {
    let path = std::path::Path::new(file);
    let job: Option<hooks::HookInput> = store::read_json(path);
    let _ = std::fs::remove_file(path);
    if let Some(inp) = job {
        let _ = std::panic::catch_unwind(|| hooks::handle_bg(&inp, &Config::load()));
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
    let sessions = store::open_sessions();
    if sessions.is_empty() {
        println!("🫧 No chats open. Start Claude Code and say hi.");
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
    let Some(s) = find_session(who) else {
        println!("No session called \"{who}\". Try `drift status`.");
        return 1;
    };
    match steer::send(&s.id, &note) {
        Ok(()) if s.busy => {
            println!("🫧 Sent. It reaches Claude after its next step.");
            0
        }
        Ok(()) if hooks::listening(&s.id) => {
            println!("🫧 Sent. Claude was idle, so it's waking up with it now.");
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

/// Listens while Claude is idle; exit 2 with the steer on stderr wakes it (asyncRewake).
fn run_wait() -> i32 {
    if std::env::var_os(llm::CHILD_ENV).is_some() {
        return 0;
    }
    let raw = read_stdin();
    let Ok(inp) = serde_json::from_str::<hooks::HookInput>(&raw) else { return 0 };
    match std::panic::catch_unwind(|| hooks::wait_for_steer(&inp)) {
        Ok(Some(text)) => {
            eprintln!("{text}");
            2
        }
        _ => 0,
    }
}

fn find_session(who: &str) -> Option<drift_engine::Session> {
    // Open chats first, so a folder name means the chat you have open there.
    let mut sessions = store::open_sessions();
    sessions.extend(store::list_sessions());
    sessions
        .iter()
        .find(|s| s.id == who || s.id.starts_with(who))
        .or_else(|| sessions.iter().find(|s| s.name == who))
        .cloned()
}

fn attach(on: bool, args: &[String]) -> i32 {
    let Some(who) = args.first() else {
        println!("Which session? Try `drift status`, or type /drift-buddy:{} inside it.", if on { "attach" } else { "detach" });
        return 1;
    };
    let Some(s) = find_session(who) else {
        println!("No session called \"{who}\". Try `drift status`.");
        return 1;
    };
    match store::update_session(&s.id, |s| s.detached = !on) {
        Ok(()) if on => {
            println!("🫧 Back on {}.", s.name);
            0
        }
        Ok(()) => {
            println!("🫧 Detached from {}.", s.name);
            0
        }
        Err(e) => {
            println!("Couldn't save that ({e}). Try again.");
            1
        }
    }
}
