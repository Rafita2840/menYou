//! Plain text on the clipboard (the launcher's Copy and Paste).

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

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
