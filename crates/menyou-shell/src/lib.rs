//! Windows shell integration: the app bar, hiding and restoring Explorer's taskbar,
//! and the monitor list. Later also the open-window list, icons and launching apps.
//!
//! Everything here is Windows-only; on other systems the crate is empty so the
//! rest of the workspace still builds and tests.

#[cfg(windows)]
pub mod appbar;
#[cfg(windows)]
pub mod monitors;
#[cfg(windows)]
pub mod taskbar;
