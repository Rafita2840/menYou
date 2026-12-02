//! The monitors, with their rectangles and DPI.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::core::BOOL;

/// One display.
#[derive(Debug, Clone, Copy)]
pub struct Monitor {
    pub handle: HMONITOR,
    /// The whole monitor, in physical pixels.
    pub rect: RECT,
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
            dpi,
        });
    }
    true.into()
}
