//! Switching virtual desktops (Phase 4).
//!
//! Windows has no public API to switch desktops, and the internal one changes between
//! builds. MenYou presses the same keys a person would, Ctrl+Win+Left or Right, which
//! works on every build and leaves the animation to Windows.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LCONTROL, VK_LEFT, VK_LWIN, VK_RIGHT,
};

/// Which way to switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Previous,
    Next,
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if vk == VK_LEFT || vk == VK_RIGHT || vk == VK_LWIN {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Switches to the previous or next virtual desktop. Past the last one Windows
/// does nothing.
pub fn switch(direction: Direction) -> bool {
    let arrow = match direction {
        Direction::Previous => VK_LEFT,
        Direction::Next => VK_RIGHT,
    };
    let inputs = [
        key(VK_LCONTROL, false),
        key(VK_LWIN, false),
        key(arrow, false),
        key(arrow, true),
        key(VK_LWIN, true),
        key(VK_LCONTROL, true),
    ];
    // SAFETY: a slice of fully built keyboard inputs.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent as usize == inputs.len()
}
