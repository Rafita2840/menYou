//! Other apps' notification area icons (T14, D11). `menyou_trayhook.dll`, loaded
//! into Explorer, copies their `Shell_NotifyIcon` messages to MenYou's tray host
//! window; apps already running are asked to add their icons again. Built like
//! nutch's tray provider (MIT).

use menyou_core::apps::{Pixels, premultiply};
use menyou_core::tray::{Icon, click};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DI_MASK, DI_NORMAL, DrawIconEx, FindWindowExW, GetCursorPos,
    GetWindowThreadProcessId, HHOOK, HICON, HOOKPROC, HWND_BROADCAST, IsWindow, PostThreadMessageW,
    SendNotifyMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC, WM_CONTEXTMENU,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_NULL,
    WM_RBUTTONDOWN, WM_RBUTTONUP,
};
use windows::core::{HSTRING, PCSTR, PWSTR, w};

/// The class of MenYou's tray host window, which the hook sends its copies to.
pub const HOST_CLASS: windows::core::PCWSTR = w!("MenYou.TrayHost");
/// The mark the hook puts on its copies (`menyou_trayhook::MARK`).
pub const MARK: usize = 0x4D59_5452;
/// `NIN_SELECT`.
const SELECT: u32 = 0x400;

/// What a click on an icon is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Left,
    Double,
    Right,
    Middle,
}

/// The bytes of a copy the hook sent, if `lparam` of a `WM_COPYDATA` is one.
///
/// # Safety
/// `lparam` must be the `lParam` of a `WM_COPYDATA` message being handled now; the
/// slice is valid only until the window procedure returns.
pub unsafe fn copied<'a>(lparam: LPARAM) -> Option<&'a [u8]> {
    // SAFETY: the sender passes a structure valid for this call.
    let data = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() }?;
    if data.dwData != MARK || data.lpData.is_null() {
        return None;
    }
    // SAFETY: as long as the structure says, copied by the system.
    Some(unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) })
}

/// The window of an icon.
pub fn window_of(icon: &Icon) -> HWND {
    HWND(icon.window as usize as *mut _)
}

/// Whether the app behind an icon still has its window.
pub fn alive(icon: &Icon) -> bool {
    // SAFETY: any handle is accepted.
    unsafe { IsWindow(Some(window_of(icon))) }.as_bool()
}

/// Tells the app of `icon` about a click, as the taskbar would.
pub fn press(icon: &Icon, press: Press) {
    if icon.callback == 0 {
        return;
    }
    let window = window_of(icon);
    let mut messages = match press {
        Press::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        Press::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        Press::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
        Press::Middle => vec![WM_MBUTTONDOWN, WM_MBUTTONUP],
    };
    // Newer apps also hear what the click meant.
    if icon.version >= 3 {
        match press {
            Press::Left => messages.push(SELECT),
            Press::Right => messages.push(WM_CONTEXTMENU),
            _ => {}
        }
    }
    let mut pointer = POINT::default();
    // SAFETY: valid out pointers; the messages carry numbers, not pointers, and a
    // window that has gone makes them fail harmlessly.
    unsafe {
        let _ = GetCursorPos(&mut pointer);
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        // So the menu or window it opens may come to the front.
        let _ = AllowSetForegroundWindow(process);
        for (wparam, lparam) in click(icon, &messages, (pointer.x, pointer.y)) {
            if let Err(e) =
                SendNotifyMessageW(window, icon.callback, WPARAM(wparam), LPARAM(lparam))
            {
                log::debug!("tray click: {e}");
            }
        }
    }
}

/// The picture of an icon handle, `side` pixels square, premultiplied. Icon handles
/// in a tray message are valid only while it is handled.
pub fn picture(icon: u32, side: u32) -> Option<Pixels> {
    // Icon handles are shared between the processes of a session.
    let icon = HICON(icon as usize as *mut _);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side as i32,
            biHeight: -(side as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let length = side as usize * side as usize * 4;
    // SAFETY: the section holds `length` bytes, read only after drawing into it and
    // before it is deleted; every GDI object is released.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, bitmap.into());
        let draw = |flags| {
            std::ptr::write_bytes(bits.cast::<u8>(), 0, length);
            DrawIconEx(dc, 0, 0, icon, side as i32, side as i32, 0, None, flags).is_ok()
        };
        let pixels = draw(DI_NORMAL).then(|| {
            let mut data = std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec();
            // An icon without alpha says where it is solid in its mask: black there.
            if data.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) && draw(DI_MASK) {
                let mask = std::slice::from_raw_parts(bits.cast::<u8>(), length);
                let pixels = data.as_chunks_mut::<4>().0;
                for (pixel, mask) in pixels.iter_mut().zip(mask.as_chunks::<4>().0) {
                    if mask[0] == 0 {
                        pixel[3] = 0xFF;
                    } else {
                        pixel.fill(0);
                    }
                }
            }
            premultiply(&mut data);
            Pixels {
                width: side,
                height: side,
                data,
            }
        });
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        pixels
    }
}

/// The path of the program that owns `window`.
fn program_of(window: HWND) -> Option<String> {
    let mut process = 0;
    // SAFETY: valid out pointer.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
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

/// The description in a program's version information.
fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: the block is as large as asked for, and the pointers VerQueryValueW
    // returns point into it, with the length it says.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        let query = |what: &str| -> Option<(*const u16, usize)> {
            let mut value = std::ptr::null_mut();
            let mut length = 0;
            let found = VerQueryValueW(
                block.as_ptr().cast(),
                &HSTRING::from(what),
                &mut value,
                &mut length,
            );
            (found.as_bool() && !value.is_null() && length > 0)
                .then_some((value.cast_const().cast::<u16>(), length as usize))
        };
        let (translation, length) = query(r"\VarFileInfo\Translation")?;
        if length < 4 {
            return None;
        }
        let (language, page) = (*translation, *translation.add(1));
        let key = format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription");
        let (text, length) = query(&key)?;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

/// What the program behind an icon calls itself, else its file name.
pub fn program_name(icon: &Icon) -> String {
    let Some(path) = program_of(window_of(icon)) else {
        return String::new();
    };
    description(&path).unwrap_or_else(|| {
        std::path::Path::new(&path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

/// Explorer's taskbar thread. Other programs may own windows of that class too.
pub fn explorer_thread() -> Option<u32> {
    let mut previous = None;
    loop {
        // SAFETY: walks the top-level windows of one class.
        let window = unsafe { FindWindowExW(None, previous, w!("Shell_TrayWnd"), None) }.ok()?;
        previous = Some(window);
        let explorers =
            program_of(window).is_some_and(|path| path.to_lowercase().ends_with(r"\explorer.exe"));
        if explorers {
            // SAFETY: a window just found.
            return Some(unsafe { GetWindowThreadProcessId(window, None) });
        }
    }
}

/// The hook while it is installed. Dropping it unhooks.
pub struct Hook {
    handle: HHOOK,
    pub thread: u32,
}

impl Hook {
    /// Loads `menyou_trayhook.dll` from next to `menyou.exe` into Explorer's taskbar
    /// thread, then asks running apps to add their icons again.
    pub fn install() -> Result<Self, String> {
        // Resolved, because winget starts a portable install through a link in
        // another folder, and the library sits next to the real file.
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let library = std::fs::canonicalize(&exe)
            .unwrap_or(exe)
            .with_file_name("menyou_trayhook.dll");
        if !library.is_file() {
            return Err(format!("{} is missing", library.display()));
        }
        let path = HSTRING::from(library.as_os_str());
        let thread = explorer_thread().ok_or("Explorer's taskbar was not found")?;
        // SAFETY: loads our own library by its full path. The function has the
        // signature of a hook procedure. The library stays loaded here so the
        // address stays valid.
        let hook = unsafe {
            let module = LoadLibraryW(&path).map_err(|e| e.to_string())?;
            let function = GetProcAddress(module, PCSTR(c"menyou_tray_hook".as_ptr().cast()))
                .ok_or("the hook is not in the library")?;
            let procedure: HOOKPROC = Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT,
            >(function));
            let handle = SetWindowsHookExW(WH_CALLWNDPROC, procedure, Some(module.into()), thread)
                .map_err(|e| e.to_string())?;
            // Wakes the thread, which loads the library then.
            let _ = PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0));
            Self { handle, thread }
        };
        gather();
        Ok(hook)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: removes the hook this value installed.
        if let Err(e) = unsafe { UnhookWindowsHookEx(self.handle) } {
            log::debug!("tray unhook: {e}");
        }
    }
}

/// Asks the running apps to add their icons again (the `TaskbarCreated` broadcast).
fn gather() {
    // SAFETY: a registered message without parameters, to every top-level window.
    unsafe {
        let created =
            windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(w!("TaskbarCreated"));
        if let Err(e) = SendNotifyMessageW(HWND_BROADCAST, created, WPARAM(0), LPARAM(0)) {
            log::debug!("cannot ask for the tray icons: {e}");
        }
    }
}
