//! Starting with Windows, and the logon safety net for the taskbar.
//!
//! Both are values under the current user's `Run` and `RunOnce` keys, so they need
//! no admin rights and go away with the user's profile.
//!
//! - `Run\MenYou` starts MenYou at every sign-in (`start_with_windows`).
//! - `RunOnce\MenYouRestoreTaskbar` is written while MenYou hides the taskbar and
//!   removed when it gives it back. If Windows shuts down before MenYou could restore
//!   it, Windows runs `menyou --logon-restore` once at the next sign-in, which puts
//!   back the user's own auto-hide setting.

use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_BINARY, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW,
    RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_ONCE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce");
/// Where Task Manager's Startup apps page keeps an app turned off.
const APPROVED: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("MenYou");
const RESTORE_NAME: PCWSTR = w!("MenYouRestoreTaskbar");

/// The command line in `Run\MenYou` for this `menyou.exe`.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn read_string(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut size = 0u32;
    // SAFETY: the first call only asks for the size; the second fills a buffer of it.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let len = buf.iter().position(|&u| u == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

fn write_string(key: PCWSTR, name: PCWSTR, value: &str) -> Result<(), String> {
    let units: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    // SAFETY: `units` is a NUL-terminated string that outlives the call.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ.0,
            Some(units.as_ptr().cast()),
            (units.len() * 2) as u32,
        )
    }
    .ok()
    .map_err(|e| e.to_string())
}

/// Deletes a value; a value that is not there counts as deleted.
fn delete(key: PCWSTR, name: PCWSTR) -> Result<(), String> {
    // SAFETY: plain registry call with constant names.
    let status: WIN32_ERROR = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) };
    if status.is_ok() || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(status.to_hresult().message())
    }
}

/// The command MenYou starts with at sign-in, if it does.
pub fn registered() -> Option<String> {
    read_string(RUN, NAME)
}

/// Whether MenYou starts at sign-in: registered, and not turned off in Task
/// Manager's Startup apps.
pub fn enabled() -> bool {
    registered().is_some() && !turned_off_in_task_manager()
}

/// Task Manager writes a 12-byte value whose first byte is odd when the app is
/// turned off there.
fn turned_off_in_task_manager() -> bool {
    let mut data = [0u8; 12];
    let mut size = data.len() as u32;
    // SAFETY: `data` is as large as `size` says.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            NAME,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && size > 0 && data[0] & 1 == 1
}

/// Makes MenYou start at sign-in with `exe`, or stop doing so.
///
/// `explicit` is a change the user just made (not a config read at start): turning
/// it on then also clears a "Disabled" left by Task Manager's Startup apps page, so
/// the switch does what it says. On a plain start that choice is respected.
pub fn set(on: bool, exe: &Path, explicit: bool) -> Result<(), String> {
    if !on {
        delete(RUN, NAME)?;
        return Ok(());
    }
    let command = command_for(exe);
    if registered().as_deref() != Some(command.as_str()) {
        write_string(RUN, NAME, &command)?;
    }
    if explicit && turned_off_in_task_manager() {
        // Two zero bytes first mean "enabled" to Task Manager.
        let data = [2u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        // SAFETY: `data` outlives the call.
        let _ = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                APPROVED,
                NAME,
                REG_BINARY.0,
                Some(data.as_ptr().cast()),
                data.len() as u32,
            )
        };
    }
    Ok(())
}

/// Arms the one-shot restore at the next sign-in. Called while the taskbar is hidden.
pub fn arm_logon_restore() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let command = format!("\"{}\" --logon-restore", exe.display());
    if read_string(RUN_ONCE, RESTORE_NAME).as_deref() == Some(command.as_str()) {
        return;
    }
    if let Err(e) = write_string(RUN_ONCE, RESTORE_NAME, &command) {
        log::warn!("could not arm the taskbar restore for the next sign-in: {e}");
    }
}

/// Disarms it once the taskbar is back.
pub fn disarm_logon_restore() {
    if let Err(e) = delete(RUN_ONCE, RESTORE_NAME) {
        log::warn!("could not remove the taskbar restore for the next sign-in: {e}");
    }
}
