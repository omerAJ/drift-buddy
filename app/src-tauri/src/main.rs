// Drift Buddy's window. Reads the same state the hooks write; the only things it changes are the
// human's: steers, goal edits, "Not drift", pause.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use drift_engine::{check, paths, steer, store, Config, Mood, Session};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

#[derive(Serialize)]
struct SessionView {
    #[serde(flatten)]
    s: Session,
    shown: Mood,
    needs_you: bool,
    checking: bool,
}

#[derive(Serialize)]
struct View {
    sessions: Vec<SessionView>,
    paused: bool,
    now: i64,
}

const DAY: i64 = 24 * 3600 * 1000;

#[tauri::command]
fn list() -> View {
    let now = store::now_ms();
    let cfg = Config::load();
    let mut sessions: Vec<SessionView> = store::list_sessions()
        .into_iter()
        .filter(|s| now - s.last_event_at < DAY)
        .map(|s| {
            let shown = s.display_mood(now);
            SessionView { needs_you: shown.needs_you(), checking: s.is_checking(now), shown, s }
        })
        .collect();
    let rank = |v: &SessionView| match v.shown {
        Mood::Lost => 0,
        Mood::Drifting => 1,
        Mood::Asleep | Mood::Unknown => 3,
        _ => 2,
    };
    sessions.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.s.last_event_at.cmp(&a.s.last_event_at)));
    View { sessions, paused: cfg.paused, now }
}

fn e2s(e: std::io::Error) -> String {
    e.to_string()
}

#[tauri::command]
fn send_steer(id: String, note: String) -> Result<(), String> {
    steer::send(&id, &note).map_err(e2s)
}
#[tauri::command]
fn cancel_steer(id: String) -> Result<(), String> {
    steer::cancel(&id).map_err(e2s)
}
#[tauri::command]
fn confirm_goal(id: String) -> Result<(), String> {
    steer::confirm_goal(&id).map_err(e2s)
}
#[tauri::command]
fn edit_goal(id: String, text: String, done_when: String, rules: Vec<String>, tell: bool) -> Result<(), String> {
    steer::edit_rules(&id, &rules).map_err(e2s)?;
    steer::edit_goal(&id, &text, &done_when, tell).map_err(e2s)
}
#[tauri::command]
fn not_drift(id: String) -> Result<(), String> {
    check::not_drift(&id).map_err(e2s)
}
#[tauri::command]
fn accept_pivot(id: String) -> Result<(), String> {
    steer::accept_pivot(&id).map_err(e2s)
}
#[tauri::command]
fn dismiss_pivot(id: String) -> Result<(), String> {
    steer::dismiss_pivot(&id).map_err(e2s)
}
#[tauri::command]
fn forget(id: String) -> Result<(), String> {
    store::forget_session(&id).map_err(e2s)
}
#[tauri::command]
fn set_paused(paused: bool) -> Result<(), String> {
    Config::set_paused(paused).map(|_| ()).map_err(e2s)
}

/// Close the buddy. It won't reopen by itself for a while (`drift open` brings it back).
#[tauri::command]
fn quit(app: AppHandle) {
    let _ = Config::update(|c| c.window_quit_at = Some(store::now_ms()));
    save_geometry(&app);
    app.exit(0);
}

/// Step between sizes, keeping the bottom-right corner where it is.
#[tauri::command]
fn set_mode(window: WebviewWindow, mode: String, count: u32) -> Result<(), String> {
    let n = count.max(1) as f64;
    let (w, h) = match mode.as_str() {
        "minimal" => (64.0, (16.0 + 48.0 * n).clamp(64.0, 440.0)),
        "compact" => (400.0, (20.0 + 68.0 * n).clamp(88.0, 440.0)),
        "wide" => (880.0, 420.0),
        _ => (380.0, 780.0),
    };
    resize_anchored(&window, w, h).map_err(|e| e.to_string())
}

fn resize_anchored(window: &WebviewWindow, w: f64, h: f64) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let pos = window.outer_position()?;
    let size = window.outer_size()?;
    let mut new = LogicalSize::new(w, h).to_physical::<u32>(scale);
    let x = pos.x + size.width as i32 - new.width as i32;
    let y = pos.y + size.height as i32 - new.height as i32;
    let (x, y) = fit(window, x, y, &mut new);
    window.set_size(new)?;
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}

/// Keep a window fully inside the work area of the monitor it's on (shrinking it if it's too big).
fn fit(window: &WebviewWindow, x: i32, y: i32, size: &mut PhysicalSize<u32>) -> (i32, i32) {
    let m = window
        .monitor_from_point(x as f64 + size.width as f64 / 2.0, y as f64 + 10.0)
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(m) = m else { return (x, y) };
    let area = m.work_area();
    let (ax, ay, aw, ah) = (area.position.x, area.position.y, area.size.width, area.size.height);
    size.width = size.width.min(aw).max(40);
    size.height = size.height.min(ah).max(40);
    (x.clamp(ax, ax + (aw - size.width) as i32), y.clamp(ay, ay + (ah - size.height) as i32))
}

/// Pop one session out into its own always-on-top window.
#[tauri::command]
fn pop_out(app: AppHandle, id: String) -> Result<(), String> {
    let label = format!("pop-{}", paths::safe_id(&id));
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = WebviewUrl::App(format!("index.html?session={}", paths::safe_id(&id)).into());
    WebviewWindowBuilder::new(&app, &label, url)
        .title("Drift Buddy")
        .inner_size(380.0, 780.0)
        .min_inner_size(56.0, 56.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
struct Geometry {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

static GEOMETRY: Mutex<Option<Geometry>> = Mutex::new(None);

fn geometry_file() -> std::path::PathBuf {
    paths::home().join("window.json")
}

fn save_geometry(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if let (Ok(p), Ok(s)) = (w.outer_position(), w.outer_size()) {
            let _ = store::write_json(&geometry_file(), &Geometry { x: p.x, y: p.y, w: s.width, h: s.height });
        }
    }
}

/// Last spot if it's still on a screen, else the bottom-right corner.
fn place(window: &WebviewWindow) {
    let monitors = window.available_monitors().unwrap_or_default();
    if let Some(g) = store::read_json::<Geometry>(&geometry_file()) {
        let visible = monitors.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            g.x >= p.x - 20 && g.y >= p.y - 20 && g.x < p.x + s.width as i32 - 40 && g.y < p.y + s.height as i32 - 40
        });
        if visible && g.w >= 60 && g.h >= 60 {
            let mut size = PhysicalSize::new(g.w, g.h);
            let (x, y) = fit(window, g.x, g.y, &mut size);
            let _ = window.set_size(size);
            let _ = window.set_position(PhysicalPosition::new(x, y));
            return;
        }
    }
    if let Ok(Some(m)) = window.primary_monitor() {
        let scale = m.scale_factor();
        let area = m.work_area();
        if let Ok(mut size) = window.outer_size() {
            let margin = (24.0 * scale) as i32;
            let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
            let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
            let (x, y) = fit(window, x, y, &mut size);
            let _ = window.set_size(size);
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn main() {
    // One buddy at a time: the lock is held for the life of the process.
    let Some(lock) = store::try_lock(&paths::app_lock_file()) else { return };
    let _ = std::fs::remove_file(paths::home().join("quit"));

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list, send_steer, cancel_steer, confirm_goal, edit_goal, not_drift, accept_pivot, dismiss_pivot, forget, set_paused, quit, set_mode, pop_out
        ])
        .setup(move |app| {
            app.manage(Mutex::new(Some(lock)));
            if let Some(w) = app.get_webview_window("main") {
                place(&w);
                let _ = w.show();
            }
            // `drift setup` / `drift uninstall` ask us to step aside via a file.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(700));
                if paths::home().join("quit").exists() {
                    handle.exit(0);
                    break;
                }
                let dirty = GEOMETRY.lock().ok().and_then(|mut g| g.take());
                if let Some(g) = dirty {
                    let _ = store::write_json(&geometry_file(), &g);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) && !window.is_minimized().unwrap_or(false) {
                if let (Ok(p), Ok(s)) = (window.outer_position(), window.outer_size()) {
                    if s.width < 60 || s.height < 60 || p.x < -10_000 || p.y < -10_000 {
                        return; // minimized or mid-transition: not a real spot
                    }
                    if let Ok(mut g) = GEOMETRY.lock() {
                        *g = Some(Geometry { x: p.x, y: p.y, w: s.width, h: s.height });
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| store::log_error("window", &e));
}
