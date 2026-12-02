//! A tiny second process that brings the taskbar back if MenYou is killed (D2).
//!
//! A kill from Task Manager runs no code in MenYou, so it can't restore anything
//! itself. The watchdog waits on MenYou's process handle (no polling) and, if the
//! taskbar's state file is still there when MenYou ends, restores it.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

/// Starts the watchdog for this process.
pub fn spawn() {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            log::warn!("no watchdog: can't find menyou.exe: {e}");
            return;
        }
    };
    match Command::new(exe)
        .arg("--watchdog")
        .arg(std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
    {
        Ok(child) => log::info!("watchdog started (pid {})", child.id()),
        Err(e) => log::warn!("no watchdog: {e}"),
    }
}

/// Runs as the watchdog of `pid`.
pub fn run(pid: u32) -> i32 {
    let handle = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(handle) => handle,
        Err(e) => {
            log::warn!("can't watch MenYou {pid}: {e}");
            return 1;
        }
    };
    unsafe {
        WaitForSingleObject(handle, INFINITE);
        let _ = CloseHandle(handle);
    }
    if menyou_shell::taskbar::left_hidden() {
        log::warn!("MenYou {pid} ended without restoring the taskbar; restoring it");
        menyou_shell::taskbar::restore();
    }
    0
}
