//! The window picker (T24): clicking an app with several windows opens a small
//! list of them above its button, like Alt+Tab for one app.
//!
//! The window and its state exist only while it is open (D7).

use std::cell::RefCell;

use menyou_core::layout::popup_x;
use menyou_render::{Align, Color, Fill, Shape, Surface, Tint};
use menyou_shell::apps as shell_apps;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, PostMessageW, SW_SHOW,
    SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE,
    WM_APP, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub const CLASS: PCWSTR = w!("MenYou.Picker");
/// Posted to the picker to close it outside the message that asked.
const WM_DISMISS: u32 = WM_APP + 21;
/// `WM_MOUSELEAVE` (in the Controls part of the Windows API).
const WM_MOUSELEAVE: u32 = 0x02A3;

/// The same glass as the launcher.
const TINT: Tint = Tint {
    rgb: 0x202020,
    opacity: 0.82,
};
const WHITE: u32 = 0xFFFFFF;
const TEXT: Color = Color::new(WHITE, 1.0);
const QUIET: Color = Color::new(WHITE, 0.55);
const SELECTED: Color = Color::new(WHITE, 0.10);
const HOVER: Color = Color::new(WHITE, 0.05);
const CLOSE_HOVER: Color = Color::new(0xC42B1C, 0.9);

/// Sizes at 100% scaling.
const WIDTH: f32 = 360.0;
const ROW_H: f32 = 40.0;
const PAD: f32 = 6.0;
const ICON: f32 = 20.0;
const CLOSE: f32 = 28.0;
/// Gap between the bar and the picker.
const GAP: f32 = 8.0;

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Row(usize),
    /// A row's close button.
    Close(usize),
}

struct Row {
    window: isize,
    title: String,
}

struct Open {
    hwnd: HWND,
    surface: Option<Surface>,
    scale: f32,
    size: (i32, i32),
    /// The app whose windows these are.
    app: String,
    /// Its icon's bitmap key, as the bar drew it.
    icon: String,
    rows: Vec<Row>,
    /// The window that was in front when the picker opened.
    front: Option<isize>,
    selected: usize,
    hover: Option<Spot>,
    tracking: bool,
    /// Where the picker sits: under it the bar's edge, for re-placing as rows go.
    anchor: Anchor,
}

/// Where to put the picker.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    /// The button's horizontal centre, in screen pixels.
    pub center: i32,
    /// The bar's top (bar at the bottom) or bottom (bar at the top), in screen pixels.
    pub edge: i32,
    /// Whether the picker goes above the bar.
    pub above: bool,
    /// The monitor the bar is on.
    pub monitor: RECT,
    pub dpi: u32,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Runs `f` on the open picker, or does nothing while it is busy.
fn with<T>(f: impl FnOnce(&mut Open) -> T) -> Option<T> {
    OPEN.with(|o| o.try_borrow_mut().ok()?.as_mut().map(f))
}

struct Metrics {
    s: f32,
}

impl Metrics {
    fn u(&self, px: f32) -> f32 {
        (px * self.s).round()
    }

    fn height(&self, rows: usize) -> i32 {
        (2.0 * self.u(PAD) + rows as f32 * self.u(ROW_H)) as i32
    }

    /// The row and spot at `(x, y)` in the window, for `rows` rows `width` wide.
    fn spot(&self, x: i32, y: i32, rows: usize, width: i32) -> Option<Spot> {
        let (x, y) = (x as f32, y as f32 - self.u(PAD));
        if y < 0.0 {
            return None;
        }
        let row = (y / self.u(ROW_H)) as usize;
        if row >= rows {
            return None;
        }
        let close_x = width as f32 - self.u(PAD) - self.u(6.0) - self.u(CLOSE);
        if x >= close_x && x < close_x + self.u(CLOSE) {
            Some(Spot::Close(row))
        } else {
            Some(Spot::Row(row))
        }
    }
}

/// Opens the picker for `app`'s `windows`, whose button is at `anchor`. `icon` is
/// the bitmap key the bar drew the app's icon with.
pub fn open(app: &str, icon: &str, windows: &[isize], front: Option<isize>, anchor: Anchor) {
    close();
    let rows: Vec<Row> = windows
        .iter()
        .map(|&window| Row {
            window,
            title: shell_apps::title(window),
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let composed = crate::app::with_renderer(|r| r.is_some());
    let mut ex_style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    if composed {
        ex_style |= WS_EX_NOREDIRECTIONBITMAP;
    }
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let created = unsafe {
        CreateWindowExW(
            ex_style,
            CLASS,
            w!("MenYou window picker"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
    };
    let hwnd = match created {
        Ok(hwnd) => hwnd,
        Err(e) => {
            log::error!("could not open the window picker: {e}");
            return;
        }
    };
    let round = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
    }
    let surface = crate::app::with_renderer(|r| {
        r.map(|r| r.attach(hwnd, Fill::Glass(TINT), crate::app::glass()))
            .transpose()
            .unwrap_or_else(|e| {
                log::error!("could not give the window picker its glass: {e}");
                None
            })
    });
    let scale = anchor.dpi as f32 / 96.0;
    let selected = front
        .and_then(|f| rows.iter().position(|r| r.window == f))
        .map_or(0, |i| (i + 1) % rows.len());
    OPEN.set(Some(Open {
        hwnd,
        surface,
        scale,
        size: ((WIDTH * scale).round() as i32, 0),
        app: app.to_owned(),
        icon: icon.to_owned(),
        rows,
        front,
        selected,
        hover: None,
        tracking: false,
        anchor,
    }));
    refresh();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        // Allowed: the click on the bar is this process's last input.
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Closes the picker. Returns the app it was open for.
pub fn close() -> Option<String> {
    let open = OPEN.with(|o| o.try_borrow_mut().ok()?.take())?;
    let Open {
        hwnd, surface, app, ..
    } = open;
    drop(surface);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    Some(app)
}

/// Drops rows whose window has gone; closes the picker when none are left.
pub fn windows_changed() {
    let left = with(|o| {
        o.rows.retain(|r| shell_apps::exists(r.window));
        o.selected = o.selected.min(o.rows.len().saturating_sub(1));
        o.hover = None;
        o.rows.len()
    });
    match left {
        Some(0) => {
            close();
        }
        Some(_) => refresh(),
        None => {}
    }
}

/// Sizes and places the window for its rows, then draws it.
fn refresh() {
    let Some((hwnd, x, y, width, height)) = with(|o| {
        let m = Metrics { s: o.scale };
        let height = m.height(o.rows.len());
        let width = o.size.0;
        let a = o.anchor;
        let gap = m.u(GAP) as i32;
        let x = popup_x(a.center, width, a.monitor.left + gap, a.monitor.right - gap);
        let y = if a.above {
            a.edge - gap - height
        } else {
            a.edge + gap
        };
        o.size.1 = height;
        (o.hwnd, x, y, width, height)
    }) else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE,
        );
    }
    with(paint);
}

fn paint(o: &mut Open) {
    let m = Metrics { s: o.scale };
    let (width, height) = o.size;
    let w = width as f32;
    let accent = crate::app::accent();
    crate::app::with_renderer(|renderer| {
        let (Some(renderer), Some(surface)) = (renderer, o.surface.as_ref()) else {
            return;
        };
        let has_icon = renderer.painter().is_some_and(|p| p.has_bitmap(&o.icon));
        let pad = m.u(PAD);
        let row_h = m.u(ROW_H);
        let mut shapes: Vec<Shape> = Vec::with_capacity(o.rows.len() * 5);
        for (i, row) in o.rows.iter().enumerate() {
            let y = pad + i as f32 * row_h;
            let back = if i == o.selected {
                Some(SELECTED)
            } else if matches!(o.hover, Some(Spot::Row(k) | Spot::Close(k)) if k == i) {
                Some(HOVER)
            } else {
                None
            };
            if let Some(color) = back {
                shapes.push(Shape::Rect {
                    x: pad,
                    y,
                    w: w - 2.0 * pad,
                    h: row_h,
                    radius: m.u(4.0),
                    color,
                });
            }
            if o.front == Some(row.window) {
                // The window that was in front, marked as the bar marks the active app.
                let mark = m.u(16.0);
                shapes.push(Shape::Rect {
                    x: pad,
                    y: y + (row_h - mark) / 2.0,
                    w: m.u(3.0).max(2.0),
                    h: mark,
                    radius: m.u(1.5),
                    color: Color::new(accent, 1.0),
                });
            }
            let icon = m.u(ICON);
            let ix = pad + m.u(12.0);
            let iy = (y + (row_h - icon) / 2.0).round();
            if has_icon {
                shapes.push(Shape::Bitmap {
                    x: ix,
                    y: iy,
                    w: icon,
                    h: icon,
                    key: &o.icon,
                });
            }
            let close_w = m.u(CLOSE);
            let close_x = w - pad - m.u(6.0) - close_w;
            let tx = ix + icon + m.u(10.0);
            let title = if row.title.is_empty() {
                "(untitled)"
            } else {
                row.title.as_str()
            };
            shapes.push(Shape::Text {
                x: tx,
                y,
                w: (close_x - tx - m.u(6.0)).max(0.0),
                h: row_h,
                text: title,
                size: m.u(13.0),
                weight: 400,
                align: Align::Left,
                color: if row.title.is_empty() { QUIET } else { TEXT },
            });
            let close_hovered = o.hover == Some(Spot::Close(i));
            let row_hovered = matches!(o.hover, Some(Spot::Row(k)) if k == i);
            if close_hovered || row_hovered || i == o.selected {
                if close_hovered {
                    shapes.push(Shape::Rect {
                        x: close_x,
                        y: y + (row_h - close_w) / 2.0,
                        w: close_w,
                        h: close_w,
                        radius: m.u(4.0),
                        color: CLOSE_HOVER,
                    });
                }
                shapes.push(Shape::Text {
                    x: close_x,
                    y,
                    w: close_w,
                    h: row_h,
                    text: "\u{2715}",
                    size: m.u(11.0),
                    weight: 400,
                    align: Align::Center,
                    color: if close_hovered { TEXT } else { QUIET },
                });
            }
        }
        if let Err(e) = surface.paint(renderer, width as u32, height.max(1) as u32, &shapes) {
            log::warn!("could not draw the window picker: {e}");
        }
    });
}

/// Brings the window in `row` to the front and closes the picker.
fn pick(row: usize) {
    let Some(Some(window)) = with(|o| o.rows.get(row).map(|r| r.window)) else {
        return;
    };
    shell_apps::activate(window);
    close();
}

/// Asks the window in `row` to close and takes its row away. The window may ask to
/// save first; if it stays, the next window change brings it back to the bar, and
/// the picker can be opened again.
fn close_row(row: usize) {
    let window = with(|o| {
        if row >= o.rows.len() {
            return None;
        }
        let window = o.rows.remove(row).window;
        o.selected = o.selected.min(o.rows.len().saturating_sub(1));
        o.hover = None;
        Some((window, o.rows.is_empty()))
    })
    .flatten();
    let Some((window, empty)) = window else {
        return;
    };
    shell_apps::close(window);
    if empty {
        close();
    } else {
        refresh();
    }
}

fn point(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

fn spot_at(lparam: LPARAM) -> Option<Spot> {
    let (x, y) = point(lparam);
    with(|o| Metrics { s: o.scale }.spot(x, y, o.rows.len(), o.size.0)).flatten()
}

pub unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                // Clicking elsewhere closes it, as a menu does.
                let _ = unsafe { PostMessageW(Some(hwnd), WM_DISMISS, WPARAM(0), LPARAM(0)) };
            }
            LRESULT(0)
        }
        WM_DISMISS | WM_CLOSE => {
            if with(|o| o.hwnd == hwnd) == Some(true) {
                close();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            let step = |delta: isize| {
                with(|o| {
                    let n = o.rows.len() as isize;
                    o.selected = (o.selected as isize + delta).rem_euclid(n) as usize;
                });
                refresh();
            };
            match key {
                k if k == VK_ESCAPE.0 => {
                    close();
                }
                k if k == VK_RETURN.0 => {
                    if let Some(row) = with(|o| o.selected) {
                        pick(row);
                    }
                }
                k if k == VK_DELETE.0 => {
                    if let Some(row) = with(|o| o.selected) {
                        close_row(row);
                    }
                }
                k if k == VK_DOWN.0 || k == VK_TAB.0 => step(1),
                k if k == VK_UP.0 => step(-1),
                _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let spot = spot_at(lparam);
            let changed = with(|o| {
                if !o.tracking {
                    o.tracking = true;
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = unsafe { TrackMouseEvent(&mut track) };
                }
                std::mem::replace(&mut o.hover, spot) != spot
            });
            if changed == Some(true) {
                with(paint);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let changed = with(|o| {
                o.tracking = false;
                o.hover.take().is_some()
            });
            if changed == Some(true) {
                with(paint);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            match spot_at(lparam) {
                Some(Spot::Row(row)) => pick(row),
                Some(Spot::Close(row)) => close_row(row),
                None => {}
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
