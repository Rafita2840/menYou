//! The clock's text in the user's own Windows formats (T13).

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

/// The time and the date to show now, and how many milliseconds until the minute
/// changes.
pub fn now() -> (String, String, u32) {
    // SAFETY: no preconditions.
    let time = unsafe { GetLocalTime() };
    let left =
        60_000 - (u32::from(time.wSecond) * 1000 + u32::from(time.wMilliseconds)).min(59_999);
    (time_text(&time), date_text(&time), left)
}

fn time_text(time: &SYSTEMTIME) -> String {
    let mut buffer = [0u16; 64];
    // SAFETY: a buffer with its length; null locale and format mean the user's own.
    let len = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(time),
            PCWSTR::null(),
            Some(&mut buffer),
        )
    };
    text(&buffer, len)
}

fn date_text(time: &SYSTEMTIME) -> String {
    let mut buffer = [0u16; 64];
    // SAFETY: as above.
    let len = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            Some(time),
            PCWSTR::null(),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    text(&buffer, len)
}

/// The returned length counts the closing nul.
fn text(buffer: &[u16], len: i32) -> String {
    let len = (len.max(1) as usize - 1).min(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}
