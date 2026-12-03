//! App icons and names as the shell shows them. Slow (they can read files and
//! start COM servers), so call these from a worker thread with COM initialized.

use menyou_core::apps::{Pixels, is_path, premultiply};
use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, SelectObject,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY,
    SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DrawIconEx, GCLP_HICON, GetClassLongPtrW, HICON, ICON_BIG, SMTO_ABORTIFHUNG,
    SMTO_BLOCK, SendMessageTimeoutW, WM_GETICON,
};
use windows::core::HSTRING;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The shell's parsing name for an app id: a path as is, an AppUserModelID
/// through the Apps folder.
fn parsing_name(app: &str) -> HSTRING {
    if is_path(app) {
        HSTRING::from(expand(app))
    } else {
        HSTRING::from(format!("shell:AppsFolder\\{app}"))
    }
}

/// Expands `%VARIABLES%` in a path.
pub fn expand(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else {
            break;
        };
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&rest[..start]);
        match std::env::var(name) {
            Ok(value) if !name.is_empty() => out.push_str(&value),
            _ => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

/// The icon of an app (AppUserModelID or path), `side` pixels square,
/// premultiplied.
pub fn of_app(app: &str, side: u32) -> Result<Pixels> {
    let side = side.clamp(1, 256);
    let size = SIZE {
        cx: side as i32,
        cy: side as i32,
    };
    // SAFETY: a valid name; the bitmap is deleted after its pixels are copied.
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&parsing_name(app), None)?;
        let bitmap = factory.GetImage(size, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT)?;
        let pixels = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        pixels
    }
}

/// The name the shell shows for an app, such as "Windows Terminal".
pub fn name_of(app: &str) -> Option<String> {
    // SAFETY: a valid name; the string is freed after it is copied.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&parsing_name(app), None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        text.map(|t| t.trim_end_matches(".exe").to_owned())
            .filter(|t| !t.is_empty())
    }
}

/// The icon a window gives itself, for apps the shell has no icon for.
pub fn of_window(handle: isize, side: u32) -> Result<Pixels> {
    let window = HWND(handle as *mut std::ffi::c_void);
    let side = side.clamp(1, 256) as i32;
    // SAFETY: the window may belong to a hung app, so the message has a timeout;
    // the bitmap and DC are released before returning.
    unsafe {
        let mut result = 0usize;
        SendMessageTimeoutW(
            window,
            WM_GETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(0),
            SMTO_BLOCK | SMTO_ABORTIFHUNG,
            200,
            Some(&mut result),
        );
        if result == 0 {
            result = GetClassLongPtrW(window, GCLP_HICON);
        }
        if result == 0 {
            return Err("the window has no icon".into());
        }
        let icon = HICON(result as *mut std::ffi::c_void);
        let info = BITMAPINFO {
            bmiHeader: header(side, side),
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        let drawn = DrawIconEx(dc, 0, 0, icon, side, side, 0, None, DI_NORMAL);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let pixels = match drawn {
            Ok(()) => {
                let len = (side * side * 4) as usize;
                let mut data = std::slice::from_raw_parts(bits as *const u8, len).to_vec();
                // Old icons without alpha draw fully transparent.
                if data.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
                    data.as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .for_each(|p| p[3] = 255);
                }
                premultiply(&mut data);
                Ok(Pixels {
                    width: side as u32,
                    height: side as u32,
                    data,
                })
            }
            Err(e) => Err(e.into()),
        };
        let _ = DeleteObject(bitmap.into());
        pixels
    }
}

fn header(width: i32, height: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        // Negative: top row first.
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    }
}

/// The premultiplied pixels of a 32-bit bitmap.
///
/// # Safety
/// `bitmap` must be a live bitmap handle.
unsafe fn pixels(bitmap: HBITMAP) -> Result<Pixels> {
    let mut object = BITMAP::default();
    // SAFETY: a structure of the size given.
    let read = unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut object).cast()),
        )
    };
    let (width, height) = (object.bmWidth, object.bmHeight.abs());
    if read == 0 || !(1..=256).contains(&width) || !(1..=256).contains(&height) {
        return Err("the icon cannot be read".into());
    }
    let mut info = BITMAPINFO {
        bmiHeader: header(width, height),
        ..Default::default()
    };
    let mut data = vec![0u8; (width * height * 4) as usize];
    // SAFETY: the buffer holds `height` rows of `width` pixels, as `info` asks.
    let rows = unsafe {
        let dc = CreateCompatibleDC(None);
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(data.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        rows
    };
    if rows != height {
        return Err("the icon cannot be read".into());
    }
    if data.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        data.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| p[3] = 255);
    }
    premultiply(&mut data);
    Ok(Pixels {
        width: width as u32,
        height: height as u32,
        data,
    })
}
