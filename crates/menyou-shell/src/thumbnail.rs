//! Live window previews drawn by DWM (T25). MenYou only says where each one goes;
//! DWM keeps it current, so a preview costs MenYou nothing per frame.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};

use crate::apps::hwnd;

/// A preview of one window inside another. Dropping it removes the preview.
pub struct Thumbnail(isize);

impl Thumbnail {
    /// Shows `source` inside `destination` (hidden until [`Thumbnail::place`]).
    pub fn new(destination: HWND, source: isize) -> Option<Self> {
        // SAFETY: both handles may be stale; DWM then returns an error.
        match unsafe { DwmRegisterThumbnail(destination, hwnd(source)) } {
            Ok(id) => Some(Self(id)),
            Err(e) => {
                log::debug!("no preview of window {source:#x}: {e}");
                None
            }
        }
    }

    /// The source window's size in pixels, or (0, 0).
    pub fn source_size(&self) -> (i32, i32) {
        // SAFETY: the id came from DwmRegisterThumbnail.
        unsafe { DwmQueryThumbnailSourceSize(self.0) }.map_or((0, 0), |s| (s.cx, s.cy))
    }

    /// Shows the preview at `(x, y, w, h)` in the destination window's client area.
    pub fn place(&self, (x, y, w, h): (i32, i32, i32, i32)) {
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_VISIBLE
                | DWM_TNP_OPACITY
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            opacity: 255,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
            ..Default::default()
        };
        // SAFETY: the id came from DwmRegisterThumbnail; the struct outlives the call.
        if let Err(e) = unsafe { DwmUpdateThumbnailProperties(self.0, &properties) } {
            log::debug!("could not place a preview: {e}");
        }
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: the id came from DwmRegisterThumbnail and is released once.
        let _ = unsafe { DwmUnregisterThumbnail(self.0) };
    }
}
