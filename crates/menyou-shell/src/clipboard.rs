//! Plain text on the clipboard (the launcher's Copy and Paste), and watching it
//! for the launcher's clipboard history.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LCONTROL, VK_V,
};
use windows::core::w;

/// `CF_UNICODETEXT`.
const UNICODE_TEXT: u32 = 13;

/// Puts `text` on the clipboard. Returns whether it worked.
pub fn set_text(owner: HWND, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the clipboard is opened and closed here; the memory is either handed to
    // the clipboard or freed.
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return false;
        }
        let done = (|| -> windows::core::Result<()> {
            EmptyClipboard()?;
            let memory: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
            let target = GlobalLock(memory).cast::<u16>();
            if target.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(windows::core::Error::from_thread());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
            let _ = GlobalUnlock(memory);
            if let Err(e) = SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(memory));
                return Err(e);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        done.is_ok()
    }
}

/// The text on the clipboard, if there is any.
pub fn text(owner: HWND) -> Option<String> {
    // SAFETY: the clipboard is opened and closed here; its memory is only read while locked.
    unsafe {
        IsClipboardFormatAvailable(UNICODE_TEXT).ok()?;
        OpenClipboard(Some(owner)).ok()?;
        let read = (|| {
            let data = GetClipboardData(UNICODE_TEXT).ok()?;
            let memory = HGLOBAL(data.0);
            let source = GlobalLock(memory).cast::<u16>();
            if source.is_null() {
                return None;
            }
            let mut len = 0;
            while *source.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(source, len));
            let _ = GlobalUnlock(memory);
            Some(text)
        })();
        let _ = CloseClipboard();
        read
    }
}

/// Starts sending `WM_CLIPBOARDUPDATE` to `hwnd` whenever the clipboard changes.
pub fn listen(hwnd: HWND) -> bool {
    // SAFETY: plain call on our own window.
    unsafe { AddClipboardFormatListener(hwnd) }.is_ok()
}

/// Stops it.
pub fn stop_listening(hwnd: HWND) {
    // SAFETY: plain call on our own window.
    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
    }
}

/// The copied text, if it may go into a clipboard history. Password managers and
/// other apps mark secrets with formats that ask clipboard tools to leave them out,
/// as Windows' own history (Win+V) does.
pub fn text_for_history(owner: HWND) -> Option<String> {
    // SAFETY: registering a format name only returns its number.
    unsafe {
        let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        let ignore = RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"));
        if (exclude != 0 && IsClipboardFormatAvailable(exclude).is_ok())
            || (ignore != 0 && IsClipboardFormatAvailable(ignore).is_ok())
        {
            return None;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if history != 0 && IsClipboardFormatAvailable(history).is_ok() && !allows(owner, history) {
            return None;
        }
    }
    text(owner)
}

/// Reads a `CanIncludeInClipboardHistory` DWORD: 0 means "keep it out".
fn allows(owner: HWND, format: u32) -> bool {
    // SAFETY: the clipboard is opened and closed here; its memory is only read while locked.
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return false;
        }
        let value = (|| {
            let data = GetClipboardData(format).ok()?;
            let memory = HGLOBAL(data.0);
            let source = GlobalLock(memory).cast::<u32>();
            if source.is_null() {
                return None;
            }
            let value = source.read_unaligned();
            let _ = GlobalUnlock(memory);
            Some(value)
        })();
        let _ = CloseClipboard();
        value != Some(0)
    }
}

/// Presses Ctrl+V in the window in front.
pub fn paste() -> bool {
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        key(VK_LCONTROL, false),
        key(VK_V, false),
        key(VK_V, true),
        key(VK_LCONTROL, true),
    ];
    // SAFETY: a slice of fully built keyboard inputs.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize == inputs.len() }
}
