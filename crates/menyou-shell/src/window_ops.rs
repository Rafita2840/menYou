//! Doing a window action (Phase 4) to a real window.
//!
//! Windows 11 windows have invisible resize borders around what you see, so the
//! places are worked out on the visible frame (DWM's extended frame bounds) and
//! the borders added back before moving the window.

use menyou_core::window_action::{self, Rect, WindowAction};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindowVisible, IsZoomed,
    PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, ShowWindow, WM_CLOSE, WS_EX_TOPMOST,
};

use crate::monitors;

/// Whether `hwnd` is a window an action may touch: a visible top-level window of
/// another app, not the desktop or a taskbar.
pub fn is_target(hwnd: HWND) -> bool {
    if hwnd.is_invalid() {
        return false;
    }
    // SAFETY: plain queries; a stale handle just fails them.
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        if root != hwnd && !root.is_invalid() {
            return false;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return false;
        }
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf) as usize;
        let class = String::from_utf16_lossy(&buf[..len]);
        !matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }
}

fn rect(r: RECT) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// The window's rectangle and its visible frame.
fn bounds(hwnd: HWND) -> Option<(Rect, Rect)> {
    let mut outer = RECT::default();
    // SAFETY: out pointers to locals of the right size.
    unsafe { GetWindowRect(hwnd, &mut outer) }.ok()?;
    let mut frame = RECT::default();
    let visible = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            size_of::<RECT>() as u32,
        )
    };
    let frame = if visible.is_ok() { frame } else { outer };
    Some((rect(outer), rect(frame)))
}

/// Moves `hwnd` so its visible frame is `target`.
fn move_frame(hwnd: HWND, target: Rect) -> Result<(), String> {
    let (outer, frame) = bounds(hwnd).ok_or("the window is gone")?;
    let left = target.left - (frame.left - outer.left);
    let top = target.top - (frame.top - outer.top);
    let right = target.right + (outer.right - frame.right);
    let bottom = target.bottom + (outer.bottom - frame.bottom);
    // SAFETY: plain call on a window handle.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            left,
            top,
            right - left,
            bottom - top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| e.to_string())
}

/// Does `action` to `hwnd`.
pub fn act(hwnd: HWND, action: WindowAction) -> Result<(), String> {
    if !is_target(hwnd) {
        return Err("no window to act on".into());
    }
    // SAFETY: plain calls on a window handle checked above.
    unsafe {
        match action {
            WindowAction::Maximize => {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                return Ok(());
            }
            WindowAction::Minimize => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
                return Ok(());
            }
            WindowAction::Restore => {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                return Ok(());
            }
            WindowAction::Close => {
                return PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))
                    .map_err(|e| e.to_string());
            }
            WindowAction::AlwaysOnTop => {
                let topmost = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                let after = if topmost {
                    HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                };
                return SetWindowPos(
                    hwnd,
                    Some(after),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
                .map_err(|e| e.to_string());
            }
            _ => {}
        }
        // Placing a maximized or minimized window moves its normal place: restore
        // it first so the move is what shows.
        if IsZoomed(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
    let monitors = monitors::all();
    // SAFETY: any handle is accepted.
    let here = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let index = monitors
        .iter()
        .position(|m| m.handle == here)
        .ok_or("no monitor")?;
    let work = rect(monitors[index].work);
    let (_, frame) = bounds(hwnd).ok_or("the window is gone")?;
    let target = if action == WindowAction::NextMonitor {
        if monitors.len() < 2 {
            return Ok(());
        }
        let next = rect(monitors[(index + 1) % monitors.len()].work);
        window_action::carry(frame, work, next)
    } else {
        window_action::place(action, work, frame).ok_or("nothing to place")?
    };
    move_frame(hwnd, target)
}
