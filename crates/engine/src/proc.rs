//! Process helpers: no console flashes on Windows, and detached launches that don't hold Claude Code's pipes.

use std::process::{Command, Stdio};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Don't pop a console window for a child console program.
pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Start something that outlives us (the window) without inheriting our stdio,
/// so Claude Code never waits on it.
pub fn spawn_detached(cmd: &mut Command) -> std::io::Result<()> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        unsafe { make_std_handles_private() };
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn().map(|_| ())
}

/// Windows children inherit every inheritable handle, including the pipes Claude Code gave us.
/// Mark ours private so a long-lived child can't keep them open.
#[cfg(windows)]
unsafe fn make_std_handles_private() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn SetHandleInformation(h: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    // STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE
    for which in [-10i32 as u32, -11i32 as u32, -12i32 as u32] {
        let h = GetStdHandle(which);
        if !h.is_null() && h as isize != -1 {
            SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0);
        }
    }
}

/// One process, told apart from a later one that reuses its id by when it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct ProcRef {
    pub pid: u32,
    /// OS-specific start time; 0 if unknown.
    pub started: u64,
}

/// Shells and launchers that sit between Claude Code and a hook. Never the thing we want.
fn is_shell(name: &str) -> bool {
    let n = name.trim_start_matches('-').to_ascii_lowercase();
    let n = n.strip_suffix(".exe").unwrap_or(&n);
    matches!(
        n,
        "sh" | "bash" | "zsh" | "dash" | "fish" | "ksh" | "mksh" | "tcsh" | "csh" | "nu" | "env" | "busybox" | "cmd" | "powershell" | "pwsh" | "conhost"
    )
}

/// The Claude Code process this hook runs under: the nearest ancestor that isn't a shell.
/// `None` when it can't be told for sure, so callers fall back to time.
pub fn claude_process() -> Option<ProcRef> {
    let procs = os::Table::new()?;
    let mut me = std::process::id();
    let mut child = procs.info(me)?;
    for _ in 0..8 {
        let pid = child.ppid;
        if pid == 0 || pid == me {
            return None;
        }
        let p = procs.info(pid)?;
        // Windows keeps a parent's id after it exits, and may hand it to a newer process.
        if p.started != 0 && child.started != 0 && p.started > child.started {
            return None;
        }
        if !is_shell(&p.name) {
            return Some(ProcRef { pid, started: p.started });
        }
        me = pid;
        child = p;
    }
    None
}

/// Linux and macOS read one process at a time; that's cheap there.
#[cfg(not(windows))]
impl os::Table {
    fn new() -> Option<os::Table> {
        Some(os::Table)
    }
    fn info(&self, pid: u32) -> Option<Info> {
        os::info(pid)
    }
}

/// Is this process still running? `None` when the OS won't say.
pub fn alive(p: &ProcRef) -> Option<bool> {
    if p.pid == 0 {
        return None;
    }
    os::alive(p)
}

struct Info {
    ppid: u32,
    started: u64,
    name: String,
}

#[cfg(windows)]
mod os {
    use super::{Info, ProcRef};
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const SNAPPROCESS: u32 = 0x2;
    const QUERY_LIMITED: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    const ACCESS_DENIED: u32 = 5;

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        lo: u32,
        hi: u32,
    }

    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        ppid: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snap: Handle, e: *mut Entry) -> i32;
        fn Process32NextW(snap: Handle, e: *mut Entry) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn GetProcessTimes(h: Handle, c: *mut FileTime, e: *mut FileTime, k: *mut FileTime, u: *mut FileTime) -> i32;
        fn GetExitCodeProcess(h: Handle, code: *mut u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
        fn GetLastError() -> u32;
    }

    struct Owned(Handle);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    fn open(pid: u32) -> Result<Owned, u32> {
        let h = unsafe { OpenProcess(QUERY_LIMITED, 0, pid) };
        if h.is_null() {
            Err(unsafe { GetLastError() })
        } else {
            Ok(Owned(h))
        }
    }

    fn started(h: &Owned) -> u64 {
        let (mut c, mut e, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        if unsafe { GetProcessTimes(h.0, &mut c, &mut e, &mut k, &mut u) } == 0 {
            return 0;
        }
        ((c.hi as u64) << 32) | c.lo as u64
    }

    /// One snapshot of every process: parent and name by id.
    pub(super) struct Table(std::collections::HashMap<u32, (u32, String)>);

    impl Table {
        pub(super) fn new() -> Option<Table> {
            let snap = unsafe { CreateToolhelp32Snapshot(SNAPPROCESS, 0) };
            if snap.is_null() || snap as isize == -1 {
                return None;
            }
            let snap = Owned(snap);
            let mut map = std::collections::HashMap::new();
            let mut e = Entry { size: std::mem::size_of::<Entry>() as u32, usage: 0, pid: 0, heap: 0, module: 0, threads: 0, ppid: 0, priority: 0, flags: 0, exe: [0; 260] };
            let mut ok = unsafe { Process32FirstW(snap.0, &mut e) } != 0;
            while ok {
                let len = e.exe.iter().position(|&c| c == 0).unwrap_or(e.exe.len());
                map.insert(e.pid, (e.ppid, String::from_utf16_lossy(&e.exe[..len])));
                ok = unsafe { Process32NextW(snap.0, &mut e) } != 0;
            }
            Some(Table(map))
        }

        pub(super) fn info(&self, pid: u32) -> Option<Info> {
            let (ppid, name) = self.0.get(&pid)?.clone();
            let started = open(pid).map(|h| started(&h)).unwrap_or(0);
            Some(Info { ppid, started, name })
        }
    }

    pub(super) fn alive(p: &ProcRef) -> Option<bool> {
        let h = match open(p.pid) {
            Ok(h) => h,
            Err(ACCESS_DENIED) => return None,
            Err(_) => return Some(false),
        };
        let mut code = 0u32;
        if unsafe { GetExitCodeProcess(h.0, &mut code) } != 0 && code != STILL_ACTIVE {
            return Some(false);
        }
        let s = started(&h);
        Some(p.started == 0 || s == 0 || s == p.started)
    }
}

#[cfg(target_os = "linux")]
mod os {
    pub(super) struct Table;
    use super::{Info, ProcRef};

    /// From /proc/<pid>/stat: state, parent, start time (clock ticks since boot) and name.
    fn stat(pid: u32) -> Option<(char, Info)> {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (open, close) = (s.find('(')?, s.rfind(')')?);
        let name = s.get(open + 1..close)?.to_string();
        let rest: Vec<&str> = s.get(close + 1..)?.split_whitespace().collect();
        let state = rest.first()?.chars().next()?;
        let ppid = rest.get(1)?.parse().ok()?;
        let started = rest.get(19)?.parse().ok()?;
        Some((state, Info { ppid, started, name }))
    }

    pub(super) fn info(pid: u32) -> Option<Info> {
        stat(pid).map(|(_, i)| i)
    }

    pub(super) fn alive(p: &ProcRef) -> Option<bool> {
        match stat(p.pid) {
            Some((state, i)) => Some(!matches!(state, 'Z' | 'X') && (p.started == 0 || i.started == p.started)),
            None if std::path::Path::new("/proc/self/stat").exists() => Some(false),
            None => None,
        }
    }
}

#[cfg(target_os = "macos")]
mod os {
    pub(super) struct Table;
    use super::{Info, ProcRef};
    use std::ffi::c_void;

    const PIDTBSDINFO: i32 = 3;
    const SZOMB: u32 = 5;

    /// `struct proc_bsdinfo` from <sys/proc_info.h>.
    #[repr(C)]
    struct BsdInfo {
        flags: u32,
        status: u32,
        xstatus: u32,
        pid: u32,
        ppid: u32,
        uid: u32,
        gid: u32,
        ruid: u32,
        rgid: u32,
        svuid: u32,
        svgid: u32,
        rfu: u32,
        comm: [u8; 16],
        name: [u8; 32],
        nfiles: u32,
        pgid: u32,
        pjobc: u32,
        tdev: u32,
        tpgid: u32,
        nice: i32,
        start_sec: u64,
        start_usec: u64,
    }

    extern "C" {
        fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: *mut c_void, size: i32) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
    }

    fn bsd(pid: u32) -> Option<BsdInfo> {
        let mut b: BsdInfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<BsdInfo>() as i32;
        let n = unsafe { proc_pidinfo(pid as i32, PIDTBSDINFO, 0, &mut b as *mut BsdInfo as *mut c_void, size) };
        (n == size).then_some(b)
    }

    fn cstr(b: &[u8]) -> String {
        let len = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        String::from_utf8_lossy(&b[..len]).into_owned()
    }

    pub(super) fn info(pid: u32) -> Option<Info> {
        let b = bsd(pid)?;
        let name = if b.name[0] != 0 { cstr(&b.name) } else { cstr(&b.comm) };
        Some(Info { ppid: b.ppid, started: b.start_sec * 1_000_000 + b.start_usec, name })
    }

    pub(super) fn alive(p: &ProcRef) -> Option<bool> {
        if unsafe { kill(p.pid as i32, 0) } != 0 {
            return match std::io::Error::last_os_error().raw_os_error() {
                Some(1) => None, // EPERM: it's there, just not ours
                _ => Some(false),
            };
        }
        match bsd(p.pid) {
            Some(b) => Some(b.status != SZOMB && (p.started == 0 || b.start_sec * 1_000_000 + b.start_usec == p.started)),
            None => Some(true),
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod os {
    pub(super) struct Table;
    use super::{Info, ProcRef};
    pub(super) fn info(_: u32) -> Option<Info> {
        None
    }
    pub(super) fn alive(_: &ProcRef) -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_tracks_processes() {
        // Our parent (cargo, or whatever ran the tests) is alive and isn't a shell, or is skipped.
        let me = os::Table::new().and_then(|t| t.info(std::process::id())).expect("can read our own process");
        assert!(me.ppid != 0 && !me.name.is_empty());
        let mine = ProcRef { pid: std::process::id(), started: me.started };
        assert_eq!(alive(&mine), Some(true));
        // Same id, different start: a reused id, so not ours.
        assert_eq!(alive(&ProcRef { pid: mine.pid, started: me.started.wrapping_add(7) }), Some(false));
        if let Some(p) = claude_process() {
            assert_eq!(alive(&p), Some(true));
        }
        // A child that has exited.
        let mut c = std::process::Command::new(if cfg!(windows) { "cmd" } else { "true" });
        if cfg!(windows) {
            c.args(["/c", "exit"]);
        }
        let mut child = c.spawn().unwrap();
        let pid = child.id();
        let started = os::Table::new().and_then(|t| t.info(pid)).map(|i| i.started).unwrap_or(0);
        child.wait().unwrap();
        drop(child);
        assert_eq!(alive(&ProcRef { pid, started }), Some(false));
        assert!(is_shell("-bash") && is_shell("PowerShell.exe") && !is_shell("claude.exe") && !is_shell("node"));
    }
}
