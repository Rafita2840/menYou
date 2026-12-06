//! Windows' minimize and restore animation, which aims at Explorer's hidden
//! taskbar and so plays towards the centre of the screen (T27). MenYou can turn
//! it off while it runs (`bar.minimize_animation: false`).

use windows::Win32::UI::WindowsAndMessaging::{
    ANIMATIONINFO, SPI_GETANIMATION, SPI_SETANIMATION, SPIF_SENDCHANGE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

/// Whether Windows animates windows as they minimize and restore.
pub fn on() -> Option<bool> {
    let mut info = ANIMATIONINFO {
        cbSize: size_of::<ANIMATIONINFO>() as u32,
        iMinAnimate: 0,
    };
    // SAFETY: `info` is the structure this call fills, with its size set.
    unsafe {
        SystemParametersInfoW(
            SPI_GETANIMATION,
            info.cbSize,
            Some((&raw mut info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    Some(info.iMinAnimate != 0)
}

/// Marks that MenYou turned the animation off, so the watchdog can turn it back
/// on if MenYou is killed.
fn marker() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(
        std::path::PathBuf::from(base)
            .join("menyou")
            .join("animation-off"),
    )
}

/// Turns the animation off, leaving a marker for [`restore_if_left_off`].
pub fn turn_off() -> bool {
    if let Some(path) = marker() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, "");
    }
    set(false)
}

/// Turns the animation back to `before` and removes the marker.
pub fn restore(before: bool) -> bool {
    if let Some(path) = marker() {
        let _ = std::fs::remove_file(path);
    }
    set(before)
}

/// For the watchdog: turns the animation back on if MenYou ended with it off.
pub fn restore_if_left_off() -> bool {
    match marker() {
        Some(path) if path.exists() => restore(true),
        _ => false,
    }
}

/// Turns the animation on or off for this sign-in only: the change is not saved,
/// so signing out brings back your own setting even if MenYou never restores it.
fn set(on: bool) -> bool {
    let mut info = ANIMATIONINFO {
        cbSize: size_of::<ANIMATIONINFO>() as u32,
        iMinAnimate: i32::from(on),
    };
    // SAFETY: as in `on`.
    unsafe {
        SystemParametersInfoW(
            SPI_SETANIMATION,
            info.cbSize,
            Some((&raw mut info).cast()),
            SPIF_SENDCHANGE,
        )
    }
    .is_ok()
}
