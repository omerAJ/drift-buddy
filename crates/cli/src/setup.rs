//! `drift setup` / `drift uninstall`: few steps, all reversible.

use drift_engine::{hooks, llm, paths, store, Config};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const REPO: &str = "omerAJ/drift-buddy";

fn ok(msg: &str) {
    println!("  ✓ {msg}");
}
fn warn(msg: &str) {
    println!("  ~ {msg}");
}
fn fail(msg: &str) -> i32 {
    println!("  ✗ {msg}");
    1
}

pub fn setup(args: &[String]) -> i32 {
    let no_window = args.iter().any(|a| a == "--no-window");
    let keep_status = args.iter().any(|a| a == "--keep-statusline");
    println!("🫧 Setting up Drift Buddy");

    // 1. Put the binaries where the plugin's hooks look for them.
    let installed = match install_binaries() {
        Ok(p) => p,
        Err(e) => return fail(&format!("Couldn't copy the binaries: {e}. Close the buddy window and try again.")),
    };
    ok(&format!("installed to {}", paths::plugin_bin_dir().display()));

    // 2. Remember where `claude` is, since hooks may run with a thinner PATH.
    let claude = llm::find_claude(&Config::default());
    let _ = Config::update(|c| {
        if let Some(p) = &claude {
            c.claude_path = p.to_string_lossy().into_owned();
        }
        c.window_quit_at = None;
    });
    if claude.is_none() {
        return fail("Couldn't find the `claude` command. Install Claude Code, then run `drift setup` again.");
    }

    // 3. The plugin (hooks). Install it, or update it if it's already there.
    let cfg = Config::load();
    if plugin_installed() {
        let _ = llm::run_cli(&cfg, &["plugin", "marketplace", "update", "drift-buddy"]);
        match llm::run_cli(&cfg, &["plugin", "update", "drift-buddy@drift-buddy"]) {
            Ok(_) => ok("plugin up to date"),
            Err(e) => warn(&format!("couldn't update the plugin ({e}). It still works.")),
        }
    } else {
        let _ = llm::run_cli(&cfg, &["plugin", "marketplace", "add", REPO]);
        match llm::run_cli(&cfg, &["plugin", "install", "drift-buddy@drift-buddy", "--scope", "user"]) {
            Ok(_) if plugin_installed() => ok("plugin installed"),
            Ok(_) | Err(_) => {
                return fail(&format!(
                    "Couldn't install the plugin. Run `claude plugin marketplace add {REPO}` and `claude plugin install drift-buddy@drift-buddy`, then `drift setup` again."
                ))
            }
        }
    }

    // 4. Status line.
    if keep_status {
        warn("left your status line alone (--keep-statusline)");
    } else {
        match add_status_line(&installed) {
            Ok(Some(backup)) => ok(&format!("status line added (backup: {})", backup.display())),
            Ok(None) => ok("status line added"),
            Err(e) => return fail(&e),
        }
    }

    // 5. Self-test the installed copy.
    match run_selftest(&installed) {
        Ok(()) => ok("self-test passed"),
        Err(e) => return fail(&format!("Self-test failed: {e}")),
    }
    match llm::ask(&Config::load(), "Reply with ok set to true.", &json!({"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]})) {
        Ok(_) => ok("your Claude login works for checks"),
        Err(e) => warn(&format!("checks can't reach Claude yet ({e}). Run `claude` once to log in.")),
    }

    // 6. Window.
    if !no_window {
        request_window_quit(); // restart it if an old one is open
        match hooks::open_window() {
            Ok(_) => ok("buddy window is up"),
            Err(e) => warn(&format!("no window ({e}). The status line still works.")),
        }
    }
    println!("\nAll set. Start a new Claude Code session and say hi to your buddy.");
    0
}

/// Copy this `drift` and the window app (from the same folder) into the plugin's data folder.
fn install_binaries() -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let src_dir = me.parent().ok_or("no folder")?.to_path_buf();
    let bin = paths::plugin_bin_dir();
    fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let drift_dst = bin.join(paths::exe_name("drift"));
    if same_file(&me, &drift_dst) {
        return Ok(drift_dst);
    }
    replace_file(&me, &drift_dst)?;

    let app_name = if cfg!(target_os = "macos") { "Drift Buddy.app".to_string() } else { paths::exe_name("drift-buddy") };
    let app_src = src_dir.join(&app_name);
    if app_src.exists() {
        request_window_quit();
        let app_dst = bin.join(&app_name);
        if app_src.is_dir() {
            let _ = fs::remove_dir_all(&app_dst);
            copy_dir(&app_src, &app_dst).map_err(|e| e.to_string())?;
        } else {
            replace_file(&app_src, &app_dst)?;
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(&app_dst).status();
        }
    }
    Ok(drift_dst)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Windows can't overwrite a running .exe, but it can rename it out of the way.
fn replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.exists() && fs::remove_file(dst).is_err() {
        let old = dst.with_extension(format!("old{}", store::now_ms()));
        fs::rename(dst, &old).map_err(|e| format!("{} is in use ({e})", dst.display()))?;
    }
    fs::copy(src, dst).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(0o755));
    }
    // Tidy leftovers from earlier updates.
    if let (Some(dir), Some(stem)) = (dst.parent(), dst.file_stem()) {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.starts_with(&format!("{}.old", stem.to_string_lossy())) {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else if ft.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(fs::read_link(e.path())?, &to)?;
        } else {
            fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

fn settings_path() -> PathBuf {
    paths::claude_dir().join("settings.json")
}

fn is_ours(v: &Value) -> bool {
    v.get("command").and_then(Value::as_str).map(|c| c.contains("drift") && c.contains("statusline")).unwrap_or(false)
}

fn read_settings() -> Result<(Value, bool), String> {
    let p = settings_path();
    match fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok((json!({}), true)),
        Ok(t) => serde_json::from_str::<Value>(&t)
            .ok()
            .filter(Value::is_object)
            .map(|v| (v, true))
            .ok_or_else(|| format!("{} isn't valid JSON, so I left it alone. Fix it and run `drift setup` again.", p.display())),
        Err(_) => Ok((json!({}), false)),
    }
}

fn backup_settings() -> Result<Option<PathBuf>, String> {
    let p = settings_path();
    if !p.exists() {
        return Ok(None);
    }
    let b = p.with_file_name(format!("settings.json.drift-backup-{}", store::now_ms()));
    fs::copy(&p, &b).map_err(|e| format!("Couldn't back up settings.json ({e}). Nothing changed."))?;
    Ok(Some(b))
}

/// How the status line command names our binary, for both shells Claude Code may use.
fn status_command(drift: &Path) -> String {
    let mut p = drift.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        if p.contains(' ') {
            p = short_path(drift).unwrap_or(p);
        }
        p = p.replace('\\', "/");
    }
    if p.contains(' ') || p.contains('\'') {
        p = format!("'{}'", p.replace('\'', "'\\''"));
    }
    format!("{p} statusline")
}

#[cfg(windows)]
fn short_path(p: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetShortPathNameW(long: *const u16, short: *mut u16, len: u32) -> u32;
    }
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| String::from_utf16_lossy(&buf[..n]))
}

fn add_status_line(drift: &Path) -> Result<Option<PathBuf>, String> {
    let (mut settings, _) = read_settings()?;
    let ours = json!({"type": "command", "command": status_command(drift), "padding": 0});
    if settings.get("statusLine") == Some(&ours) {
        return Ok(None);
    }
    let backup = backup_settings()?;
    if let Some(prev) = settings.get("statusLine").filter(|v| !is_ours(v)).cloned() {
        let _ = Config::update(|c| c.previous_status_line = Some(prev));
    }
    settings["statusLine"] = ours;
    write_settings(&settings)?;
    Ok(backup)
}

fn write_settings(v: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    text.push('\n');
    store::write_atomic(&settings_path(), text.as_bytes()).map_err(|e| format!("Couldn't write settings.json ({e})."))
}

fn plugin_installed() -> bool {
    llm::run_cli(&Config::load(), &["plugin", "list", "--json"])
        .map(|t| t.contains("\"drift-buddy@drift-buddy\""))
        .unwrap_or(false)
}

/// Feed the installed binary a fake session in a scratch folder and read its status line back.
fn run_selftest(drift: &Path) -> Result<(), String> {
    let out = Command::new(drift)
        .arg("selftest")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("couldn't run {} ({e})", drift.display()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && text.contains("selftest ok") {
        Ok(())
    } else {
        Err(text.lines().last().unwrap_or("no output").to_string())
    }
}

/// Runs inside the installed binary: hooks in, status line out, in a throwaway home.
pub fn selftest() -> i32 {
    let home = std::env::temp_dir().join(format!("drift-selftest-{}", std::process::id()));
    let me = match std::env::current_exe() {
        Ok(m) => m,
        Err(e) => return fail(&e.to_string()),
    };
    let run = |args: &[&str], input: &Value| -> Result<String, String> {
        let mut child = Command::new(&me)
            .args(args)
            .env("DRIFT_BUDDY_HOME", &home)
            .env_remove(llm::CHILD_ENV)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let sid = "selftest-session";
    let r = (|| -> Result<(), String> {
        run(&["hook"], &json!({"session_id": sid, "hook_event_name": "SessionStart", "source": "startup", "cwd": "/tmp/selftest"}))?;
        run(&["hook"], &json!({"session_id": sid, "hook_event_name": "UserPromptSubmit", "prompt": "hi", "cwd": "/tmp/selftest"}))?;
        let line = run(&["statusline"], &json!({"session_id": sid}))?;
        if !line.contains("buddy") {
            return Err(format!("status line said: {}", line.trim()));
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&home);
    match r {
        Ok(()) => {
            println!("selftest ok");
            0
        }
        Err(e) => {
            println!("selftest failed: {e}");
            1
        }
    }
}

/// Ask a running window to quit, and wait a moment for it.
fn request_window_quit() {
    if !hooks::window_running() {
        return;
    }
    let _ = fs::write(paths::home().join("quit"), b"1");
    for _ in 0..30 {
        if !hooks::window_running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = fs::remove_file(paths::home().join("quit"));
}

pub fn uninstall(args: &[String]) -> i32 {
    // Windows can't delete a running .exe, so run from a temp copy and let this one exit.
    if cfg!(windows) && !args.iter().any(|a| a == "--relocated") {
        if let Some(code) = relocate_and_run() {
            return code;
        }
    }
    if args.iter().any(|a| a == "--relocated") {
        std::thread::sleep(Duration::from_millis(600));
    }
    println!("🫧 Removing Drift Buddy");
    request_window_quit();
    ok("window closed");

    match read_settings() {
        Ok((mut settings, true)) if settings.get("statusLine").map(is_ours).unwrap_or(false) => {
            let backup = match backup_settings() {
                Ok(b) => b,
                Err(e) => return fail(&e),
            };
            let prev = Config::load().previous_status_line;
            match prev {
                Some(p) => settings["statusLine"] = p,
                None => {
                    settings.as_object_mut().map(|o| o.remove("statusLine"));
                }
            }
            if let Err(e) = write_settings(&settings) {
                return fail(&e);
            }
            let b = backup.map(|b| format!(" (backup: {})", b.display())).unwrap_or_default();
            ok(&format!("status line removed{b}"));
        }
        Ok(_) => ok("status line already gone"),
        Err(e) => warn(&e),
    }

    match fs::remove_dir_all(paths::home()) {
        Ok(()) => ok("buddy data deleted"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ok("buddy data already gone"),
        Err(e) => warn(&format!("couldn't delete {} ({e}). Delete it by hand.", paths::home().display())),
    }
    let cfg = Config::default();
    match llm::run_cli(&cfg, &["plugin", "uninstall", "drift-buddy@drift-buddy"]) {
        Ok(_) => ok("plugin removed"),
        Err(e) if !plugin_installed() => ok(&format!("plugin already gone ({})", drift_engine::text::clip(&e, 60))),
        Err(e) => warn(&format!("couldn't remove the plugin ({e}). Run `claude plugin uninstall drift-buddy@drift-buddy`.")),
    }
    let _ = llm::run_cli(&cfg, &["plugin", "marketplace", "remove", "drift-buddy"]);
    let _ = fs::remove_dir_all(paths::plugin_data_dir());
    println!("\nAll gone. Bye for now! 🫧");
    0
}

/// Copy ourselves to temp and run the uninstall from there, without waiting.
fn relocate_and_run() -> Option<i32> {
    let me = std::env::current_exe().ok()?;
    if !me.starts_with(paths::plugin_data_dir()) {
        return None; // not inside the folder we're about to delete
    }
    let tmp = std::env::temp_dir().join(format!("drift-uninstall-{}.exe", std::process::id()));
    fs::copy(&me, &tmp).ok()?;
    // The copy shares our stdout, so its output still shows up.
    Command::new(&tmp).args(["uninstall", "--relocated"]).spawn().ok()?;
    Some(0)
}
