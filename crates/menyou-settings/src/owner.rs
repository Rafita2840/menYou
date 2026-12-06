//! The MenYou that opened the settings app, so the app closes when MenYou quits.

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

/// `--menyou <pid>`: the process id of the MenYou that opened the app.
pub fn pid(mut args: impl Iterator<Item = std::ffi::OsString>) -> Option<u32> {
    while let Some(arg) = args.next() {
        if arg == "--menyou" {
            return args.next()?.to_str()?.parse().ok();
        }
    }
    None
}

/// A handle on MenYou's process, only to see whether it has ended.
pub struct Owner(HANDLE);

impl Owner {
    pub fn open(pid: u32) -> Option<Self> {
        // SAFETY: a plain call; a bad id fails.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }
            .ok()
            .map(Self)
    }

    /// Whether MenYou has quit.
    pub fn gone(&self) -> bool {
        // SAFETY: our own open handle; a zero timeout only asks.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: opened in `open` and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
