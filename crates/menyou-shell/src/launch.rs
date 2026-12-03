//! Starting apps, and opening Windows' own Start menu and notification centre
//! (T11, T12, T13).

use menyou_core::apps::is_path;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_LWIN, VK_N,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows::core::{HSTRING, Interface, w};

use crate::icons::expand;

/// Starts an app: a program or shortcut path, or an AppUserModelID through the
/// Apps folder (packaged apps included).
pub fn launch(app: &str) {
    let file = if is_path(app) {
        expand(app)
    } else {
        format!("shell:AppsFolder\\{app}")
    };
    let file = HSTRING::from(file);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: windows::core::PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the strings outlive the call.
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        log::warn!("could not start {app}: {e}");
    }
}

/// How [`execute`] shows what it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Normal,
    Hidden,
}

/// Opens `file` (a program, document, folder or URI) with the shell, as a double click
/// does: `verb` is `open` or `runas` (as administrator), `params` the command line.
pub fn execute(
    file: &str,
    params: Option<&str>,
    verb: &str,
    show: Show,
    dir: Option<&str>,
) -> windows::core::Result<()> {
    let file = HSTRING::from(file);
    let verb = HSTRING::from(verb);
    let params = params.map(HSTRING::from);
    let dir = dir.map(HSTRING::from);
    let pcwstr = |s: &Option<HSTRING>| {
        s.as_ref().map_or(windows::core::PCWSTR::null(), |s| {
            windows::core::PCWSTR(s.as_ptr())
        })
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: windows::core::PCWSTR(verb.as_ptr()),
        lpFile: windows::core::PCWSTR(file.as_ptr()),
        lpParameters: pcwstr(&params),
        lpDirectory: pcwstr(&dir),
        nShow: match show {
            Show::Normal => SW_SHOWNORMAL.0,
            Show::Hidden => SW_HIDE.0,
        },
        ..Default::default()
    };
    // SAFETY: the strings outlive the call.
    unsafe { ShellExecuteExW(&mut info) }
}

/// The program a shortcut (`.lnk`) points at, so its running windows match the pin.
/// Call on a thread with COM initialized.
pub fn shortcut_target(path: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return None;
    }
    let path = HSTRING::from(expand(path));
    // SAFETY: plain COM calls; the buffer has its length.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&path, STGM_READ).ok()?;
        let mut target = [0u16; 1024];
        let mut data = WIN32_FIND_DATAW::default();
        link.GetPath(&mut target, &mut data, 0).ok()?;
        let len = target.iter().position(|&c| c == 0).unwrap_or(target.len());
        let target = String::from_utf16_lossy(&target[..len]);
        (!target.is_empty()).then_some(target)
    }
}

/// Opens or closes Windows' Start menu, as the Windows key does.
pub fn open_start() {
    press(&[VK_LWIN]);
}

/// Opens Windows' notification centre and calendar (Win+N).
pub fn open_notifications() {
    press(&[VK_LWIN, VK_N]);
}

/// Presses the keys in order and lets them go in reverse.
fn press(keys: &[VIRTUAL_KEY]) {
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let mut inputs: Vec<INPUT> = keys.iter().map(|&k| key(k, KEYBD_EVENT_FLAGS(0))).collect();
    inputs.extend(keys.iter().rev().map(|&k| key(k, KEYEVENTF_KEYUP)));
    // SAFETY: a slice of fully formed inputs.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::warn!("could not send keys to Windows");
    }
}
