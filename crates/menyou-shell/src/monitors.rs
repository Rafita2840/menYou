//! The monitors, with their rectangles and DPI.

use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow};
use windows::core::BOOL;

/// One display.
#[derive(Debug, Clone, Copy)]
pub struct Monitor {
    pub handle: HMONITOR,
    /// The whole monitor, in physical pixels.
    pub rect: RECT,
    /// The part app bars (MenYou's own included) leave to windows.
    pub work: RECT,
    /// Effective DPI; 96 is 100% scaling.
    pub dpi: u32,
}

impl Monitor {
    /// Scales a length in pixels at 100% to this monitor's DPI.
    pub fn scale(&self, px: u32) -> i32 {
        (px * self.dpi).div_ceil(96) as i32
    }
}

/// Every monitor attached to the desktop.
pub fn all() -> Vec<Monitor> {
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut list as *mut Vec<Monitor> as isize),
        );
    }
    list
}

/// The monitor a window is mostly on.
pub fn of_window(handle: isize) -> HMONITOR {
    // SAFETY: any handle is accepted; a stale one gives the nearest monitor.
    unsafe { MonitorFromWindow(crate::apps::hwnd(handle), MONITOR_DEFAULTTONEAREST) }
}

/// The monitor you are working on: the front window's, else the pointer's.
pub fn active() -> Option<Monitor> {
    // SAFETY: plain queries with valid out pointers.
    let handle = unsafe {
        let front = GetForegroundWindow();
        if front.is_invalid() {
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST)
        }
    };
    let all = all();
    all.iter()
        .find(|m| m.handle == handle)
        .or_else(|| all.first())
        .copied()
}

unsafe extern "system" fn collect(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the `&mut Vec<Monitor>` passed by `all`, alive for the whole call.
    let list = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(handle, &mut info) }.as_bool() {
        let (mut dpi, mut unused) = (96, 96);
        if unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) }.is_err() {
            dpi = 96;
        }
        list.push(Monitor {
            handle,
            rect: info.rcMonitor,
            work: info.rcWork,
            dpi,
        });
    }
    true.into()
}
