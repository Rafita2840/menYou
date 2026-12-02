//! Hiding Explorer's taskbar while MenYou runs, and always bringing it back (D1, D2).
//!
//! Hiding writes a small state file first. Whoever restores (MenYou on exit or panic,
//! the watchdog after a kill, or `menyou --restore-taskbar`) reads it to put back the
//! user's own auto-hide setting, then deletes it. A restore without the file still
//! shows the taskbar, so a stuck user always gets it back.

use std::cell::Cell;
use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_SHOW, EnumWindows, FindWindowW, GetClassNameW, GetWindowThreadProcessId,
    IsWindowVisible, OBJID_WINDOW, SW_HIDE, SW_SHOWNA, ShowWindow, WINEVENT_OUTOFCONTEXT,
};
use windows::core::{BOOL, w};

/// `ABS_AUTOHIDE` in the shell's app bar state.
const ABS_AUTOHIDE: isize = 0x1;
/// `ABS_ALWAYSONTOP`; Windows 11 always reports it, and it is kept as it was.
const ABS_ALWAYSONTOP: isize = 0x2;

/// The main taskbar, or `None` while Explorer is not running.
fn primary() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }
        .ok()
        .filter(|h| !h.is_invalid())
}

/// The main taskbar and the one on every other monitor.
fn all_taskbars() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut Vec<HWND> as isize));
    }
    list
}

fn is_taskbar(hwnd: HWND) -> bool {
    let mut buf = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    let class = String::from_utf16_lossy(&buf[..len]);
    class == "Shell_TrayWnd" || class == "Shell_SecondaryTrayWnd"
}

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the `&mut Vec<HWND>` passed by `all_taskbars`, alive for the whole call.
    let list = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    if is_taskbar(hwnd) {
        list.push(hwnd);
    }
    true.into()
}

fn state_file() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("menyou").join("taskbar-hidden"))
}

fn get_state(tray: HWND) -> isize {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: tray,
        ..Default::default()
    };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) as isize }
}

fn set_state(tray: HWND, state: isize) {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: tray,
        lParam: LPARAM(state),
        ..Default::default()
    };
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
}

thread_local! {
    /// Whether this thread hid the taskbar and wants it to stay hidden.
    static HIDING: Cell<bool> = const { Cell::new(false) };
    static HOOK: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
}

/// Hides every taskbar and sets auto-hide so it reserves no space.
///
/// Call again after Explorer restarts (the `TaskbarCreated` message): it re-hides the
/// new windows and keeps the state file from the first call. Must be called from a
/// thread that pumps messages, which keeps the taskbar hidden when Explorer shows it again.
pub fn hide() {
    let Some(tray) = primary() else {
        log::warn!("no taskbar found; is Explorer running?");
        return;
    };
    // Saved once: after an Explorer restart the file already holds the user's own setting.
    if let Some(path) = state_file()
        && !path.exists()
    {
        let previous = get_state(tray);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&path, format!("state={previous}\n")) {
            log::error!("could not write {}: {e}", path.display());
        }
    }
    set_state(tray, ABS_AUTOHIDE | ABS_ALWAYSONTOP);
    let bars = all_taskbars();
    for &bar in &bars {
        unsafe {
            let _ = ShowWindow(bar, SW_HIDE);
        }
    }
    HIDING.set(true);
    watch_explorer(tray);
    log::info!("taskbar hidden ({} window(s))", bars.len());
}

/// Puts the taskbar back as the user had it and forgets the saved state.
/// Safe to call more than once and from any process.
pub fn restore() {
    HIDING.set(false);
    if let Some(hook) = HOOK.take() {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
    let saved = state_file().and_then(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        let _ = std::fs::remove_file(&path);
        text.trim().strip_prefix("state=")?.parse::<isize>().ok()
    });
    let Some(tray) = primary() else {
        log::warn!("no taskbar to restore; Explorer will show it when it starts");
        return;
    };
    if let Some(state) = saved {
        set_state(tray, state);
    }
    for bar in all_taskbars() {
        unsafe {
            let _ = ShowWindow(bar, SW_SHOWNA);
        }
    }
    log::info!(
        "taskbar restored ({})",
        match saved {
            Some(s) if s & ABS_AUTOHIDE != 0 => "auto-hide on, as before",
            Some(_) => "auto-hide off, as before",
            None => "no saved state",
        }
    );
}

/// Whether a previous run hid the taskbar and did not restore it.
pub fn left_hidden() -> bool {
    state_file().is_some_and(|p| p.exists())
}

/// Explorer shows its taskbar again at times (the Start menu, some shortcuts).
/// Hide it again when that happens: an event, not a timer.
fn watch_explorer(tray: HWND) {
    if let Some(old) = HOOK.take() {
        unsafe {
            let _ = UnhookWinEvent(old);
        }
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(tray, Some(&mut pid)) };
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(on_show),
            pid,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_invalid() {
        log::warn!("could not watch Explorer; the taskbar may reappear");
    } else {
        HOOK.set(Some(hook));
    }
}

unsafe extern "system" fn on_show(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object == OBJID_WINDOW.0 && HIDING.get() && is_taskbar(hwnd) {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}
