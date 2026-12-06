//! A tiny second process that brings the taskbar back if MenYou is killed (D2).
//!
//! A kill from Task Manager runs no code in MenYou, so it can't restore anything
//! itself. The watchdog waits on MenYou's process handle (no polling) and, if the
//! taskbar's state file is still there when MenYou ends, restores it.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess,
    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
    PROCESS_SYNCHRONIZE, STARTUPINFOEXW, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
use windows::core::{PWSTR, w};

/// Starts the watchdog for this process.
///
/// Task Manager's "End task" ends a whole app group, which includes child processes, so a
/// plain child would die with MenYou and restore nothing. The watchdog is therefore started
/// as a child of Explorer (the parent-process attribute), which puts it outside MenYou's
/// group. If that fails it falls back to a plain child.
pub fn spawn() {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            log::warn!("no watchdog: can't find menyou.exe: {e}");
            return;
        }
    };
    let pid = std::process::id();
    match spawn_under_explorer(&exe, pid) {
        Ok(child) => {
            log::info!("watchdog started under Explorer (pid {child})");
            return;
        }
        Err(e) => log::warn!("watchdog under Explorer failed ({e}); starting it as a child"),
    }
    match Command::new(exe)
        .arg("--watchdog")
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
    {
        Ok(child) => log::info!(
            "watchdog started (pid {}); ending MenYou's group in Task Manager also ends it",
            child.id()
        ),
        Err(e) => log::warn!("no watchdog: {e}"),
    }
}

fn spawn_under_explorer(exe: &std::path::Path, pid: u32) -> windows::core::Result<u32> {
    let tray = unsafe { FindWindowW(w!("Shell_TrayWnd"), None)? };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(tray, Some(&mut explorer_pid)) };
    let explorer = unsafe { OpenProcess(PROCESS_CREATE_PROCESS, false, explorer_pid)? };
    let result = create_with_parent(exe, pid, explorer);
    unsafe {
        let _ = CloseHandle(explorer);
    }
    result
}

fn create_with_parent(
    exe: &std::path::Path,
    pid: u32,
    parent: HANDLE,
) -> windows::core::Result<u32> {
    // One attribute: the parent process.
    let mut size = 0usize;
    unsafe {
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
    }
    let mut buffer = vec![0u8; size];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
    unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)? };
    let attribute = unsafe {
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
            Some((&parent as *const HANDLE).cast::<c_void>()),
            size_of::<HANDLE>(),
            None,
            None,
        )
    };
    if let Err(e) = attribute {
        unsafe { DeleteProcThreadAttributeList(list) };
        return Err(e);
    }

    let mut command_line: Vec<u16> =
        std::ffi::OsStr::new(&format!("\"{}\" --watchdog {pid}", exe.display()))
            .encode_wide()
            .chain(Some(0))
            .collect();
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.lpAttributeList = list;
    let mut info = PROCESS_INFORMATION::default();
    let created = unsafe {
        CreateProcessW(
            None,
            Some(PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            false,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
            None,
            None,
            &startup.StartupInfo,
            &mut info,
        )
    };
    unsafe { DeleteProcThreadAttributeList(list) };
    created?;
    unsafe {
        let _ = CloseHandle(info.hThread);
        let _ = CloseHandle(info.hProcess);
    }
    Ok(info.dwProcessId)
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
    log::info!("watching MenYou {pid}");
    unsafe {
        WaitForSingleObject(handle, INFINITE);
        let _ = CloseHandle(handle);
    }
    if menyou_shell::taskbar::left_hidden() {
        log::warn!("MenYou {pid} ended without restoring the taskbar; restoring it");
        menyou_shell::taskbar::restore();
    }
    if menyou_shell::animation::restore_if_left_off() {
        log::warn!("MenYou {pid} ended with the minimize animation off; turned it back on");
    }
    0
}
