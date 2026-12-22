//! Windows shell integration: the app bar, hiding and restoring Explorer's taskbar,
//! the monitor list, the open-window list, icons, launching apps and the clock.
//!
//! Everything here is Windows-only; on other systems the crate is empty so the
//! rest of the workspace still builds and tests.

#[cfg(windows)]
pub mod animation;
#[cfg(windows)]
pub mod appbar;
#[cfg(windows)]
pub mod apps;
#[cfg(windows)]
pub mod clipboard;
#[cfg(windows)]
pub mod clock;
#[cfg(windows)]
pub mod desktops;
#[cfg(windows)]
pub mod files;
#[cfg(windows)]
pub mod icons;
#[cfg(windows)]
pub mod launch;
#[cfg(windows)]
pub mod monitors;
#[cfg(windows)]
pub mod startup;
#[cfg(windows)]
pub mod taskbar;
#[cfg(windows)]
pub mod thumbnail;
#[cfg(windows)]
pub mod tray;
#[cfg(windows)]
pub mod window_ops;
