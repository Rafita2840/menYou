//! Hiding Explorer's taskbar while MenYou runs, and always bringing it back (D1, D2).
//!
//! Hiding writes a small state file first. Whoever restores (MenYou on exit or panic,
//! the watchdog after a kill, or `menyou --restore-taskbar`) reads it to put back the
//! user's own auto-hide setting, then deletes it. A restore without the file still
//! shows the taskbar, so a stuck user always gets it back.
//!
//! The file is only deleted once the setting is really back: at shutdown Explorer can
//! be gone before MenYou or its watchdog restore, and deleting it then would make the
//! next start save "auto-hide on" as the user's own setting. While the taskbar is
//! hidden a one-shot `RunOnce` entry ([`crate::startup`]) also waits for the next
//! sign-in, so a shutdown that outruns MenYou is put right then.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_BINARY, RRF_RT_REG_BINARY, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EnumWindows, FindWindowW, GetClassNameW,
    GetWindowThreadProcessId, IsWindowVisible, OBJID_WINDOW, SW_HIDE, SW_SHOWNA, ShowWindow,
    WINEVENT_OUTOFCONTEXT,
};
use windows::core::{BOOL, PCWSTR, w};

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

/// Whether Explorer's taskbar exists yet.
pub fn explorer_ready() -> bool {
    primary().is_some()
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
    static HOOKS: RefCell<Vec<HWINEVENTHOOK>> = const { RefCell::new(Vec::new()) };
    /// The taskbar windows being kept hidden, so moves of other Explorer windows
    /// are told apart without asking their class.
    static TASKBARS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

fn unhook_all() {
    for hook in HOOKS.take() {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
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
    crate::startup::arm_logon_restore();
    set_state(tray, ABS_AUTOHIDE | ABS_ALWAYSONTOP);
    let bars = all_taskbars();
    for &bar in &bars {
        unsafe {
            let _ = ShowWindow(bar, SW_HIDE);
        }
    }
    TASKBARS.set(bars.iter().map(|b| b.0 as isize).collect());
    HIDING.set(true);
    watch_explorer(tray);
    log::info!("taskbar hidden ({} window(s))", bars.len());
}

/// Puts the taskbar back as the user had it and forgets the saved state.
/// Safe to call more than once and from any process. Returns whether Explorer's
/// taskbar was there to restore; when it was not, the saved state is kept for the
/// next try (the next start of MenYou, or the restore at the next sign-in).
pub fn restore() -> bool {
    HIDING.set(false);
    unhook_all();
    TASKBARS.take();
    let path = state_file();
    let saved = path.as_ref().and_then(|path| {
        let text = std::fs::read_to_string(path).ok()?;
        text.trim().strip_prefix("state=")?.parse::<isize>().ok()
    });
    let Some(tray) = primary() else {
        log::warn!("no taskbar to restore; the saved state is kept for the next try");
        return false;
    };
    if let Some(state) = saved {
        set_state(tray, state);
        // Explorer saves this itself; written too in case it is already saving its
        // settings for a shutdown and misses the change.
        save_auto_hide(state & ABS_AUTOHIDE != 0);
    }
    for bar in all_taskbars() {
        unsafe {
            let _ = ShowWindow(bar, SW_SHOWNA);
        }
    }
    if let Some(path) = &path {
        let _ = std::fs::remove_file(path);
    }
    crate::startup::disarm_logon_restore();
    log::info!(
        "taskbar restored ({})",
        match saved {
            Some(s) if s & ABS_AUTOHIDE != 0 => "auto-hide on, as before",
            Some(_) => "auto-hide off, as before",
            None => "no saved state",
        }
    );
    true
}

/// Where Explorer keeps the taskbar's settings between sign-ins; bit 0 of byte 8
/// is auto-hide.
const STUCK_RECTS: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StuckRects3");

fn save_auto_hide(on: bool) {
    let mut data = [0u8; 256];
    let mut size = data.len() as u32;
    // SAFETY: `data` is as large as `size` says, and outlives both calls.
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            STUCK_RECTS,
            w!("Settings"),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_err()
            || size < 9
        {
            return;
        }
        let byte = if on { data[8] | 1 } else { data[8] & !1 };
        if byte == data[8] {
            return;
        }
        data[8] = byte;
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            STUCK_RECTS,
            w!("Settings"),
            REG_BINARY.0,
            Some(data.as_ptr().cast()),
            size,
        );
    }
}

/// Whether a previous run hid the taskbar and did not restore it.
pub fn left_hidden() -> bool {
    state_file().is_some_and(|p| p.exists())
}

/// Explorer shows its taskbar again at times (the Start menu, some shortcuts), and
/// with auto-hide on it slides a taskbar in when the pointer reaches the screen edge,
/// which on other monitors can move the window back on screen without a show event.
/// Hide it again when either happens: events, not a timer.
fn watch_explorer(tray: HWND) {
    unhook_all();
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(tray, Some(&mut pid)) };
    let mut hooks = Vec::new();
    for event in [EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE] {
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                None,
                Some(on_event),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            log::warn!("could not watch Explorer; the taskbar may reappear");
        } else {
            hooks.push(hook);
        }
    }
    HOOKS.set(hooks);
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW.0 || !HIDING.get() {
        return;
    }
    let known = TASKBARS.with_borrow(|t| t.contains(&(hwnd.0 as isize)));
    // Moves are frequent (every Explorer window); only known taskbars are looked at.
    // A new taskbar (a monitor was plugged in) arrives with a show event.
    let taskbar = known || (event == EVENT_OBJECT_SHOW && is_taskbar(hwnd));
    if !taskbar {
        return;
    }
    if !known {
        TASKBARS.with_borrow_mut(|t| t.push(hwnd.0 as isize));
    }
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_HIDE);
            log::info!(
                "Explorer showed a taskbar again ({}); hid it",
                if event == EVENT_OBJECT_SHOW {
                    "shown"
                } else {
                    "moved"
                }
            );
        }
    }
}
