//! Reserving a screen edge with `SHAppBarMessage`, so maximized windows stop at the bar.

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};

/// Which edge an app bar sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Bottom,
    Top,
}

/// `wParam` of the callback message when another app bar or the taskbar moved.
pub const ABN_POSCHANGED: usize = 1;

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        ..Default::default()
    }
}

/// Registers `hwnd` as an app bar; the shell sends `callback_message` when it should re-place itself.
pub fn register(hwnd: HWND, callback_message: u32) -> bool {
    let mut abd = data(hwnd);
    abd.uCallbackMessage = callback_message;
    unsafe { SHAppBarMessage(ABM_NEW, &mut abd) != 0 }
}

/// Asks the shell for room of `thickness` pixels on `edge` of `monitor` and reserves it.
/// Returns the rectangle the bar window should take.
pub fn place(hwnd: HWND, monitor: RECT, edge: Edge, thickness: i32) -> RECT {
    let mut abd = data(hwnd);
    abd.uEdge = match edge {
        Edge::Bottom => ABE_BOTTOM,
        Edge::Top => ABE_TOP,
    };
    abd.rc = monitor;
    let fit = |rc: &mut RECT| match edge {
        Edge::Bottom => rc.top = rc.bottom - thickness,
        Edge::Top => rc.bottom = rc.top + thickness,
    };
    fit(&mut abd.rc);
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut abd) };
    // The shell may have moved the far edge to make room for other bars; keep our thickness.
    fit(&mut abd.rc);
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut abd) };
    abd.rc
}

/// Gives the reserved space back.
pub fn unregister(hwnd: HWND) {
    let mut abd = data(hwnd);
    abd.lParam = LPARAM(0);
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
}
