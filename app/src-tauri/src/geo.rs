//! Where the window sits and how big it is. The page decides the size (it knows its content);
//! this keeps the right corner pinned, keeps the window on screen and makes moves feel physical.

use serde::Serialize;
use std::time::Duration;
use tauri::{LogicalSize, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

/// The corner the window grows from: the one nearest the screen corner it lives in.
#[derive(Serialize, Clone, Copy)]
pub struct Anchor {
    pub right: bool,
    pub bottom: bool,
}

fn monitor_at(window: &WebviewWindow, x: i32, y: i32, w: u32, h: u32) -> Option<Monitor> {
    window
        .monitor_from_point(x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0)
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten())
}

fn rect(window: &WebviewWindow) -> Option<(i32, i32, u32, u32)> {
    let (p, s) = (window.outer_position().ok()?, window.outer_size().ok()?);
    Some((p.x, p.y, s.width, s.height))
}

fn anchor_of(window: &WebviewWindow, x: i32, y: i32, w: u32, h: u32) -> Anchor {
    let Some(m) = monitor_at(window, x, y, w, h) else { return Anchor { right: true, bottom: true } };
    let a = m.work_area();
    Anchor {
        right: x + w as i32 / 2 > a.position.x + a.size.width as i32 / 2,
        bottom: y + h as i32 / 2 > a.position.y + a.size.height as i32 / 2,
    }
}

/// Keep a rect fully inside the work area of its monitor, shrinking it if it's too big.
pub fn on_screen(window: &WebviewWindow, x: i32, y: i32, size: &mut PhysicalSize<u32>) -> (i32, i32) {
    let Some(m) = monitor_at(window, x, y, size.width, size.height) else { return (x, y) };
    let area = m.work_area();
    let (ax, ay, aw, ah) = (area.position.x, area.position.y, area.size.width, area.size.height);
    size.width = size.width.min(aw).max(40);
    size.height = size.height.min(ah).max(40);
    (x.clamp(ax, ax + (aw - size.width) as i32), y.clamp(ay, ay + (ah - size.height) as i32))
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        pub fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        pub fn GetAsyncKeyState(vkey: i32) -> i16;
        pub fn GetSystemMetrics(index: i32) -> i32;
    }
    pub const SWP_NOZORDER: u32 = 0x0004;
    pub const SWP_NOACTIVATE: u32 = 0x0010;
    pub const SWP_NOOWNERZORDER: u32 = 0x0200;
    pub const SM_SWAPBUTTON: i32 = 23;
}

#[cfg(target_os = "macos")]
mod mac {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        /// kCGEventSourceStateCombinedSessionState = 0, kCGMouseButtonLeft = 0.
        pub fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    }
}

/// Move and resize in one step, so the pinned corner never wobbles.
pub fn set_rect(window: &WebviewWindow, x: i32, y: i32, size: PhysicalSize<u32>) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let hwnd = window.hwnd()?;
        let flags = win32::SWP_NOZORDER | win32::SWP_NOACTIVATE | win32::SWP_NOOWNERZORDER;
        // SAFETY: a valid window handle from Tauri; SetWindowPos has no other preconditions.
        let ok = unsafe { win32::SetWindowPos(hwnd.0 as _, std::ptr::null_mut(), x, y, size.width as i32, size.height as i32, flags) };
        if ok != 0 {
            return Ok(());
        }
    }
    window.set_size(size)?;
    window.set_position(PhysicalPosition::new(x, y))
}

#[derive(Serialize)]
pub struct Fitted {
    w: f64,
    h: f64,
    anchor: Anchor,
}

/// Resize to `w`×`h` (logical px) keeping the anchored corner where it is.
#[tauri::command]
pub fn fit_window(window: WebviewWindow, w: f64, h: f64, right: bool, bottom: bool) -> Result<Fitted, String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let (x0, y0, w0, h0) = rect(&window).ok_or("no window")?;
    let mut size = LogicalSize::new(w.max(40.0), h.max(40.0)).to_physical::<u32>(scale);
    if size.width == w0 && size.height == h0 {
        return Ok(Fitted { w: w0 as f64 / scale, h: h0 as f64 / scale, anchor: anchor_of(&window, x0, y0, w0, h0) });
    }
    let x = if right { x0 + w0 as i32 - size.width as i32 } else { x0 };
    let y = if bottom { y0 + h0 as i32 - size.height as i32 } else { y0 };
    let (x, y) = on_screen(&window, x, y, &mut size);
    set_rect(&window, x, y, size).map_err(|e| e.to_string())?;
    Ok(Fitted { w: size.width as f64 / scale, h: size.height as f64 / scale, anchor: Anchor { right, bottom } })
}

#[tauri::command]
pub fn anchor(window: WebviewWindow) -> Anchor {
    match rect(&window) {
        Some((x, y, w, h)) => anchor_of(&window, x, y, w, h),
        None => Anchor { right: true, bottom: true },
    }
}

/// Is the primary mouse button down anywhere on screen? None where we can't tell (Linux).
/// The page uses it to know the moment a drag or resize ends.
#[tauri::command]
pub async fn pointer_held() -> Option<bool> {
    #[cfg(windows)]
    {
        // SAFETY: plain Win32 queries with no pointers.
        let held = unsafe {
            let vk = if win32::GetSystemMetrics(win32::SM_SWAPBUTTON) != 0 { 0x02 } else { 0x01 };
            win32::GetAsyncKeyState(vk) as u16 & 0x8000 != 0
        };
        return Some(held);
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: a CoreGraphics query with no pointers.
        return Some(unsafe { mac::CGEventSourceButtonState(0, 0) });
    }
    #[allow(unreachable_code)]
    None
}

/// After a drag: pull the window fully on screen and let it snap to a nearby screen edge,
/// gliding the last few pixels instead of jumping. Returns the corner it now grows from.
#[tauri::command]
pub fn settle(window: WebviewWindow) -> Anchor {
    let Some((x0, y0, w, h)) = rect(&window) else { return Anchor { right: true, bottom: true } };
    let Some(m) = monitor_at(&window, x0, y0, w, h) else { return anchor_of(&window, x0, y0, w, h) };
    let a = m.work_area();
    let snap = (36.0 * m.scale_factor()) as i32;
    let (l, t) = (a.position.x, a.position.y);
    let (r, b) = (l + a.size.width as i32, t + a.size.height as i32);
    let (wi, hi) = (w as i32, h as i32);
    let mut x = x0.clamp(l, (r - wi).max(l));
    let mut y = y0.clamp(t, (b - hi).max(t));
    if x - l < snap {
        x = l;
    } else if r - (x + wi) < snap {
        x = r - wi;
    }
    if y - t < snap {
        y = t;
    } else if b - (y + hi) < snap {
        y = b - hi;
    }
    if (x, y) != (x0, y0) {
        glide(window.clone(), (x0, y0), (x, y));
    }
    anchor_of(&window, x, y, w, h)
}

fn glide(window: WebviewWindow, from: (i32, i32), to: (i32, i32)) {
    std::thread::spawn(move || {
        const STEPS: i32 = 14;
        for i in 1..=STEPS {
            let t = i as f64 / STEPS as f64;
            let e = 1.0 - (1.0 - t).powi(3); // ease out
            let x = from.0 + ((to.0 - from.0) as f64 * e).round() as i32;
            let y = from.1 + ((to.1 - from.1) as f64 * e).round() as i32;
            let _ = window.set_position(PhysicalPosition::new(x, y));
            std::thread::sleep(Duration::from_millis(12));
        }
    });
}

/// The page has sized itself: now it's safe to show.
#[tauri::command]
pub fn ready(window: WebviewWindow) {
    let _ = window.show();
}
