//! The open app windows, as the taskbar would list them, kept current by shell
//! and window events, and the things a click does to them (T10).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use menyou_core::apps::{Facts, is_app};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DeregisterShellHookWindow, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EnumWindows, GA_ROOT,
    GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetForegroundWindow, GetPropW, GetWindow,
    GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, OBJID_WINDOW, PostMessageW, RegisterShellHookWindow, RegisterWindowMessageW,
    SC_CLOSE, SC_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_SYSCOMMAND, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, GUID, PWSTR, w};

/// Shell hook codes (`wParam` of the `SHELLHOOK` message).
pub const HSHELL_WINDOWCREATED: usize = 1;
pub const HSHELL_WINDOWDESTROYED: usize = 2;
pub const HSHELL_WINDOWACTIVATED: usize = 4;
/// Windows asks where a window's taskbar button is, to aim its minimize and
/// restore animation; `lParam` points at a [`ShellHookInfo`] (T27).
pub const HSHELL_GETMINRECT: usize = 5;
pub const HSHELL_RUDEAPPACTIVATED: usize = 0x8004;
pub const HSHELL_FLASH: usize = 0x8006;

/// An app window found by [`list`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub handle: isize,
    /// AppUserModelID when the window has one, else the executable's path.
    pub app: String,
    /// The executable's full path, for launching another window and for icons.
    pub path: String,
}

pub fn hwnd(handle: isize) -> HWND {
    HWND(handle as *mut std::ffi::c_void)
}

/// A window's text, as long as the buffer allows.
fn text(read: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 256];
    let length = read(&mut buffer).clamp(0, buffer.len() as i32) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

/// The full path of a process's executable.
fn path_of(process: u32) -> Option<String> {
    let mut name = [0u16; 1024];
    let mut length = name.len() as u32;
    // SAFETY: a buffer with its length; the handle is closed.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let found = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        found.ok()?;
    }
    Some(String::from_utf16_lossy(&name[..length as usize]))
}

/// The AppUserModelID the shell keeps for `window`, if any: packaged apps and
/// programs that set one, which the taskbar groups by.
pub fn app_id(window: HWND) -> Option<String> {
    // SAFETY: the value is cleared and the string freed after their copies.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
        let mut value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok();
        let _ = PropVariantClear(&mut value);
        let text = text?;
        let id = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        id.filter(|id| !id.is_empty())
    }
}

fn cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: a value of the size given.
    let _ = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    cloaked != 0
}

thread_local! {
    /// Explorer's virtual desktop manager, a proxy to another process; made when
    /// first needed and let go by [`release`].
    static DESKTOPS: RefCell<Option<IVirtualDesktopManager>> = const { RefCell::new(None) };
}

fn desktops() -> Option<IVirtualDesktopManager> {
    DESKTOPS.with_borrow_mut(|d| {
        if d.is_none() {
            // SAFETY: plain COM creation on a thread with COM initialized.
            *d = unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL) }.ok();
        }
        d.clone()
    })
}

/// Lets go of the COM objects this thread holds. Call before the thread leaves COM:
/// released later, inside the process's exit, a proxy to Explorer can wait forever.
pub fn release() {
    DESKTOPS.take();
}

/// The app windows, front to back, leaving out this process's own.
/// Call on a thread with COM initialized.
pub fn list() -> Vec<Found> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: the callback only uses the list during this call.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize)) };
    // SAFETY: no preconditions.
    let own = unsafe { GetCurrentProcessId() };
    let mut paths = HashMap::new();
    handles
        .into_iter()
        .filter_map(|window| found(window, own, &mut paths))
        .collect()
}

unsafe extern "system" fn collect(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: the context is the list `list` is waiting on.
    let windows = unsafe { &mut *(context.0 as *mut Vec<HWND>) };
    windows.push(window);
    true.into()
}

fn found(window: HWND, own: u32, paths: &mut HashMap<u32, String>) -> Option<Found> {
    // SAFETY: each call accepts any window handle.
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        let ex = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let title = text(|buffer| GetWindowTextW(window, buffer));
        if title.trim().is_empty() {
            return None;
        }
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        if process == own {
            return None;
        }
        let path = paths
            .entry(process)
            .or_insert_with(|| path_of(process).unwrap_or_default())
            .clone();
        let name = path.rsplit('\\').next().unwrap_or_default().to_owned();
        let cloaked = cloaked(window);
        let manager = desktops();
        let desktop = manager.as_ref().map(|d| d.GetWindowDesktopId(window));
        let on_no_desktop = cloaked
            && name.eq_ignore_ascii_case("ApplicationFrameHost.exe")
            && match &desktop {
                Some(Ok(id)) => *id == GUID::zeroed(),
                _ => true,
            };
        // Like the taskbar's default, windows on other virtual desktops are left out.
        let elsewhere = manager
            .as_ref()
            .and_then(|d| d.IsWindowOnCurrentVirtualDesktop(window).ok())
            .is_some_and(|here| !here.as_bool());
        if elsewhere && !on_no_desktop {
            return None;
        }
        let facts = Facts {
            top_level: GetAncestor(window, GA_ROOT) == window,
            visible: true,
            title,
            has_owner: GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()),
            app_window: ex & WS_EX_APPWINDOW.0 != 0,
            tool_window: false,
            no_activate: ex & WS_EX_NOACTIVATE.0 != 0,
            deleted: !GetPropW(window, w!("ITaskList_Deleted")).is_invalid(),
            cloaked,
            on_no_desktop,
            class: text(|buffer| GetClassNameW(window, buffer)),
            process: name,
        };
        if !is_app(&facts) {
            return None;
        }
        let app = app_id(window).unwrap_or_else(|| path.clone());
        if app.is_empty() {
            return None;
        }
        Some(Found {
            handle: window.0 as isize,
            app,
            path,
        })
    }
}

/// The window in front.
pub fn foreground() -> isize {
    // SAFETY: no preconditions.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// `SHELLHOOKINFO`: the window and, filled in by the answer, its button.
#[repr(C)]
pub struct ShellHookInfo {
    pub hwnd: HWND,
    pub rc: windows::Win32::Foundation::RECT,
}

/// Brings a window to the front, restoring it if it is minimized. Works from a
/// click on the bar, since the click is this process's last input.
pub fn activate(handle: isize) {
    let window = hwnd(handle);
    // SAFETY: each call accepts any window handle.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        if !SetForegroundWindow(window).as_bool() {
            SwitchToThisWindow(window, true);
        }
    }
}

/// Minimizes a window the way its own minimize button would.
pub fn minimize(handle: isize) {
    syscommand(handle, SC_MINIMIZE);
}

/// Asks a window to close, as the taskbar's "Close window" does.
pub fn close(handle: isize) {
    syscommand(handle, SC_CLOSE);
}

fn syscommand(handle: isize, command: u32) {
    // SAFETY: posting to any window is allowed; a gone window fails harmlessly.
    let _ = unsafe {
        PostMessageW(
            Some(hwnd(handle)),
            WM_SYSCOMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        )
    };
}

/// Whether the window still exists.
pub fn exists(handle: isize) -> bool {
    // SAFETY: any handle is accepted.
    unsafe { IsWindow(Some(hwnd(handle))) }.as_bool()
}

/// The title of a window.
pub fn title(handle: isize) -> String {
    // SAFETY: any handle is accepted.
    text(|buffer| unsafe { GetWindowTextW(hwnd(handle), buffer) })
}

thread_local! {
    static NOTIFY: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
}

/// Keeps the list current: until dropped, `notify` gets the registered `SHELLHOOK`
/// message (see [`Watch::shell_message`]) for windows created, destroyed,
/// activated and flashing, and `message` when a window is shown, hidden, cloaked,
/// uncloaked or brought to the front. Events only; no timer.
pub struct Watch {
    notify: HWND,
    hooks: Vec<HWINEVENTHOOK>,
    shell_message: u32,
    /// The task manager window before MenYou claimed it (Explorer's), given back on drop.
    taskman: HWND,
}

// Undocumented, but stable since Windows 2000 and used by other shells: the
// "task manager" window is the one Windows *sends* HSHELL_GETMINRECT to, and
// so the one whose answer aims the minimize and restore animations. Ordinary
// shell hook windows only get it posted, too late to answer.
windows::core::link!("user32.dll" "system" fn GetTaskmanWindow() -> HWND);
windows::core::link!("user32.dll" "system" fn SetTaskmanWindow(hwnd: HWND) -> windows::core::BOOL);

impl Watch {
    /// Must be called on the thread that owns `notify` and pumps its messages.
    pub fn start(notify: HWND, message: u32) -> Self {
        NOTIFY.set((notify.0 as isize, message));
        // SAFETY: a constant name.
        let shell_message = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
        // SAFETY: our own window.
        if !unsafe { RegisterShellHookWindow(notify) }.as_bool() {
            log::warn!("could not register for shell events; the app list may lag");
        }
        let mut hooks = Vec::new();
        for (first, last) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            // SAFETY: an out-of-context hook delivered on this thread's messages.
            let hook = unsafe {
                SetWinEventHook(
                    first,
                    last,
                    None,
                    Some(on_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.is_invalid() {
                log::warn!("could not watch window events {first:#x}-{last:#x}");
            } else {
                hooks.push(hook);
            }
        }
        // SAFETY: plain calls; `notify` is our own window.
        let taskman = unsafe { GetTaskmanWindow() };
        let watch = Self {
            notify,
            hooks,
            shell_message,
            taskman,
        };
        watch.claim_taskman();
        watch
    }

    /// Makes `notify` the window Windows asks where buttons are (T28). Called
    /// again after Explorer restarts, since it takes the role back.
    pub fn claim_taskman(&self) {
        // SAFETY: our own window.
        unsafe {
            if GetTaskmanWindow() != self.notify && !SetTaskmanWindow(self.notify).as_bool() {
                log::warn!("could not take minimize animations from Explorer");
            }
        }
    }

    /// The registered message the shell hook arrives as.
    pub fn shell_message(&self) -> u32 {
        self.shell_message
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: undoing what `start` did.
        unsafe {
            for hook in self.hooks.drain(..) {
                let _ = UnhookWinEvent(hook);
            }
            let _ = DeregisterShellHookWindow(self.notify);
            // Explorer's again, so its taskbar aims the animations once it is back.
            if GetTaskmanWindow() == self.notify {
                let _ = SetTaskmanWindow(self.taskman);
            }
        }
        NOTIFY.set((0, 0));
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    // Only whole top-level windows matter.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || window.is_invalid() {
        return;
    }
    // SAFETY: any window handle is accepted.
    if unsafe { GetAncestor(window, GA_ROOT) } != window {
        return;
    }
    let (notify, message) = NOTIFY.get();
    if notify != 0 {
        // SAFETY: posting to our own window.
        let _ = unsafe { PostMessageW(Some(hwnd(notify)), message, WPARAM(0), LPARAM(0)) };
    }
}
