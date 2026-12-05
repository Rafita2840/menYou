//! Window previews and the window picker (T24, T25): a row of an app's windows over
//! its button, each a live thumbnail drawn by DWM under the window's title.
//!
//! Resting the pointer on a running app opens it as a preview, which never takes
//! the focus and closes when the pointer leaves. Clicking an app with several
//! windows opens it as the picker, which takes the keyboard (Left, Right, Tab,
//! Enter, Delete, Esc) and closes on a click elsewhere.
//!
//! The window, its thumbnails and its state exist only while it is open (D7).

use std::cell::RefCell;

use menyou_core::layout::{fit, popup_x, tile_width};
use menyou_render::{Align, Color, Fill, Shape, Surface, Tint};
use menyou_shell::apps as shell_apps;
use menyou_shell::thumbnail::Thumbnail;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN,
    VK_RIGHT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, HWND_TOPMOST,
    KillTimer, MA_NOACTIVATE, PostMessageW, SW_SHOW, SW_SHOWNA, SWP_NOACTIVATE,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, WA_INACTIVE, WINDOW_EX_STYLE,
    WM_ACTIVATE, WM_APP, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_TIMER, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub const CLASS: PCWSTR = w!("MenYou.Picker");
/// Posted to the picker to close it outside the message that asked.
const WM_DISMISS: u32 = WM_APP + 21;
/// `WM_MOUSELEAVE` (in the Controls part of the Windows API).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Closes a preview the pointer has left, unless it came back.
const TIMER_LEAVE: usize = 1;
const LEAVE_MS: u32 = 300;

/// The same glass as the launcher.
const TINT: Tint = Tint {
    rgb: 0x202020,
    opacity: 0.82,
};
const WHITE: u32 = 0xFFFFFF;
const TEXT: Color = Color::new(WHITE, 1.0);
const QUIET: Color = Color::new(WHITE, 0.55);
const SELECTED: Color = Color::new(WHITE, 0.10);
const HOVER: Color = Color::new(WHITE, 0.06);
const CLOSE_HOVER: Color = Color::new(0xC42B1C, 0.9);

/// Sizes at 100% scaling.
const TILE_W: f32 = 220.0;
const TILE_MIN: f32 = 140.0;
const HEADER: f32 = 32.0;
const PAD: f32 = 8.0;
const ICON: f32 = 16.0;
const CLOSE: f32 = 24.0;
/// Gap between the bar and the picker, and between tiles.
const GAP: f32 = 8.0;

/// How the picker was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// By resting the pointer on a button: never takes the focus.
    Preview,
    /// By a click: takes the keyboard.
    Pick,
}

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Tile(usize),
    /// A tile's close button.
    Close(usize),
}

struct Tile {
    window: isize,
    title: String,
    thumbnail: Option<Thumbnail>,
}

struct Open {
    hwnd: HWND,
    surface: Option<Surface>,
    mode: Mode,
    scale: f32,
    size: (i32, i32),
    tile_w: i32,
    /// The app whose windows these are.
    app: String,
    /// Its icon's bitmap key, as the bar drew it.
    icon: String,
    tiles: Vec<Tile>,
    /// The window that was in front when the picker opened.
    front: Option<isize>,
    selected: Option<usize>,
    hover: Option<Spot>,
    tracking: bool,
    anchor: Anchor,
}

/// Where to put the picker.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    /// The app's button, in screen pixels.
    pub button: RECT,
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

/// The app and mode the picker is open with, if it is.
pub fn showing() -> Option<(String, Mode)> {
    with(|o| (o.app.clone(), o.mode))
}

struct Metrics {
    s: f32,
}

impl Metrics {
    fn u(&self, px: f32) -> f32 {
        (px * self.s).round()
    }

    /// The thumbnail's box height for tiles `tile_w` wide.
    fn thumb_h(&self, tile_w: i32) -> i32 {
        (tile_w as f32 * 0.6).round() as i32
    }

    fn size(&self, tiles: usize, tile_w: i32) -> (i32, i32) {
        let (pad, gap) = (self.u(PAD) as i32, self.u(GAP) as i32);
        let n = tiles.max(1) as i32;
        let width = 2 * pad + n * tile_w + (n - 1) * gap;
        let height = 2 * pad + self.u(HEADER) as i32 + self.thumb_h(tile_w) + pad;
        (width, height)
    }

    /// The left edge of tile `i`.
    fn tile_x(&self, i: usize, tile_w: i32) -> i32 {
        self.u(PAD) as i32 + i as i32 * (tile_w + self.u(GAP) as i32)
    }

    /// The thumbnail's box in tile `i`.
    fn thumb_box(&self, i: usize, tile_w: i32) -> (i32, i32, i32, i32) {
        let pad = self.u(PAD) as i32;
        let inner = self.u(6.0) as i32;
        (
            self.tile_x(i, tile_w) + inner,
            pad + self.u(HEADER) as i32,
            tile_w - 2 * inner,
            self.thumb_h(tile_w),
        )
    }

    /// The close button's left edge in tile `i`.
    fn close_x(&self, i: usize, tile_w: i32) -> i32 {
        self.tile_x(i, tile_w) + tile_w - self.u(4.0) as i32 - self.u(CLOSE) as i32
    }

    fn spot(&self, x: i32, y: i32, tiles: usize, size: (i32, i32), tile_w: i32) -> Option<Spot> {
        let pad = self.u(PAD) as i32;
        if y < pad || y >= size.1 - pad {
            return None;
        }
        let i = (0..tiles).find(|&i| {
            let left = self.tile_x(i, tile_w);
            (left..left + tile_w).contains(&x)
        })?;
        let close_x = self.close_x(i, tile_w);
        let close = self.u(CLOSE) as i32;
        let close_y = pad + (self.u(HEADER) as i32 - close) / 2;
        if (close_x..close_x + close).contains(&x) && (close_y..close_y + close).contains(&y) {
            Some(Spot::Close(i))
        } else {
            Some(Spot::Tile(i))
        }
    }
}

/// Opens the picker for `app`'s `windows`, whose button is at `anchor`. `icon` is
/// the bitmap key the bar drew the app's icon with. Replaces any open picker.
pub fn open(
    mode: Mode,
    app: &str,
    icon: &str,
    windows: &[isize],
    front: Option<isize>,
    anchor: Anchor,
) {
    close();
    if windows.is_empty() {
        return;
    }
    let composed = crate::app::with_renderer(|r| r.is_some());
    let mut ex_style: WINDOW_EX_STYLE = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    if composed {
        ex_style |= WS_EX_NOREDIRECTIONBITMAP;
    }
    if mode == Mode::Preview {
        ex_style |= WS_EX_NOACTIVATE;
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
        r.map(|r| r.attach(hwnd, &Fill::Glass(TINT), crate::app::glass()))
            .transpose()
            .unwrap_or_else(|e| {
                log::error!("could not give the window picker its glass: {e}");
                None
            })
    });
    let tiles: Vec<Tile> = windows
        .iter()
        .map(|&window| Tile {
            window,
            title: shell_apps::title(window),
            thumbnail: Thumbnail::new(hwnd, window),
        })
        .collect();
    let scale = anchor.dpi as f32 / 96.0;
    let m = Metrics { s: scale };
    let selected = match mode {
        Mode::Preview => None,
        // The window after the one in front, as a second click used to bring up.
        Mode::Pick => Some(
            front
                .and_then(|f| tiles.iter().position(|t| t.window == f))
                .map_or(0, |i| (i + 1) % tiles.len()),
        ),
    };
    OPEN.set(Some(Open {
        hwnd,
        surface,
        mode,
        scale,
        size: (0, 0),
        tile_w: m.u(TILE_W) as i32,
        app: app.to_owned(),
        icon: icon.to_owned(),
        tiles,
        front,
        selected,
        hover: None,
        tracking: false,
        anchor,
    }));
    refresh();
    unsafe {
        match mode {
            Mode::Preview => {
                let _ = ShowWindow(hwnd, SW_SHOWNA);
            }
            Mode::Pick => {
                let _ = ShowWindow(hwnd, SW_SHOW);
                // Allowed: the click on the bar is this process's last input.
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

/// Closes the picker. Returns the app and mode it was open with.
pub fn close() -> Option<(String, Mode)> {
    let open = OPEN.with(|o| o.try_borrow_mut().ok()?.take())?;
    let Open {
        hwnd,
        surface,
        app,
        mode,
        tiles,
        ..
    } = open;
    // Thumbnails and visuals go before their window.
    drop(tiles);
    drop(surface);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    Some((app, mode))
}

/// The pointer left the app's button: close a preview soon unless the pointer
/// moves onto it, or back.
pub fn leave_soon() {
    with(|o| {
        if o.mode == Mode::Preview {
            unsafe { SetTimer(Some(o.hwnd), TIMER_LEAVE, LEAVE_MS, None) };
        }
    });
}

/// Closes a preview if the pointer is on neither it nor its button.
fn close_if_left() {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    let inside = |r: &RECT| at.x >= r.left && at.x < r.right && at.y >= r.top && at.y < r.bottom;
    let stay = with(|o| {
        let mut rect = RECT::default();
        let _ = unsafe { GetWindowRect(o.hwnd, &mut rect) };
        o.mode != Mode::Preview || inside(&rect) || inside(&o.anchor.button)
    });
    if stay == Some(false) {
        close();
    }
}

/// Drops tiles whose window has gone; closes the picker when none are left.
pub fn windows_changed() {
    let left = with(|o| {
        o.tiles.retain(|t| shell_apps::exists(t.window));
        let n = o.tiles.len();
        o.selected = o.selected.map(|s| s.min(n.saturating_sub(1)));
        o.hover = None;
        n
    });
    match left {
        Some(0) => {
            close();
        }
        Some(_) => refresh(),
        None => {}
    }
}

/// Sizes and places the window and its thumbnails, then draws it.
fn refresh() {
    let Some((hwnd, x, y, width, height)) = with(|o| {
        let m = Metrics { s: o.scale };
        let a = o.anchor;
        let gap = m.u(GAP) as i32;
        let room = a.monitor.right - a.monitor.left - 2 * gap - 2 * m.u(PAD) as i32;
        o.tile_w = tile_width(
            o.tiles.len(),
            m.u(TILE_W) as i32,
            m.u(TILE_MIN) as i32,
            room,
            gap,
        );
        let (width, height) = m.size(o.tiles.len(), o.tile_w);
        o.size = (width, height);
        let center = (a.button.left + a.button.right) / 2;
        let x = popup_x(center, width, a.monitor.left + gap, a.monitor.right - gap);
        let y = if a.above {
            a.button.top - gap - height
        } else {
            a.button.bottom + gap
        };
        for (i, tile) in o.tiles.iter().enumerate() {
            if let Some(thumbnail) = &tile.thumbnail {
                thumbnail.place(fit(thumbnail.source_size(), m.thumb_box(i, o.tile_w)));
            }
        }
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
    let accent = crate::app::accent();
    crate::app::with_renderer(|renderer| {
        let (Some(renderer), Some(surface)) = (renderer, o.surface.as_ref()) else {
            return;
        };
        let has_icon = renderer.painter().is_some_and(|p| p.has_bitmap(&o.icon));
        let pad = m.u(PAD);
        let header = m.u(HEADER);
        let tile_w = o.tile_w as f32;
        let tile_h = height as f32 - 2.0 * pad;
        let mut shapes: Vec<Shape> = Vec::with_capacity(o.tiles.len() * 6);
        for (i, tile) in o.tiles.iter().enumerate() {
            let x = m.tile_x(i, o.tile_w) as f32;
            let hovered = matches!(o.hover, Some(Spot::Tile(k) | Spot::Close(k)) if k == i);
            let back = if o.selected == Some(i) {
                Some(SELECTED)
            } else if hovered {
                Some(HOVER)
            } else {
                None
            };
            if let Some(color) = back {
                shapes.push(Shape::Rect {
                    x,
                    y: pad,
                    w: tile_w,
                    h: tile_h,
                    radius: m.u(6.0),
                    color,
                });
            }
            if o.front == Some(tile.window) {
                // The window that was in front, marked as the bar marks the active app.
                let mark = m.u(16.0);
                shapes.push(Shape::Rect {
                    x: x + (tile_w - mark) / 2.0,
                    y: pad + tile_h - m.u(3.0),
                    w: mark,
                    h: m.u(3.0).max(2.0),
                    radius: m.u(1.5),
                    color: Color::new(accent, 1.0),
                });
            }
            let icon = m.u(ICON);
            let ix = x + m.u(8.0);
            let iy = (pad + (header - icon) / 2.0).round();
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
            let close_x = m.close_x(i, o.tile_w) as f32;
            let tx = ix + icon + m.u(8.0);
            let title = if tile.title.is_empty() {
                "(untitled)"
            } else {
                tile.title.as_str()
            };
            shapes.push(Shape::Text {
                x: tx,
                y: pad,
                w: (close_x - tx - m.u(4.0)).max(0.0),
                h: header,
                text: title,
                size: m.u(12.0),
                weight: 400,
                align: Align::Left,
                color: if tile.title.is_empty() { QUIET } else { TEXT },
            });
            let close_hovered = o.hover == Some(Spot::Close(i));
            if hovered || o.selected == Some(i) {
                let cy = pad + (header - close_w) / 2.0;
                if close_hovered {
                    shapes.push(Shape::Rect {
                        x: close_x,
                        y: cy,
                        w: close_w,
                        h: close_w,
                        radius: m.u(4.0),
                        color: CLOSE_HOVER,
                    });
                }
                shapes.push(Shape::Text {
                    x: close_x,
                    y: cy,
                    w: close_w,
                    h: close_w,
                    text: "\u{2715}",
                    size: m.u(10.0),
                    weight: 400,
                    align: Align::Center,
                    color: if close_hovered { TEXT } else { QUIET },
                });
            }
            if tile.thumbnail.is_none() && has_icon {
                // No preview (DWM refused): the app's icon, large, in its place.
                let (bx, by, bw, bh) = m.thumb_box(i, o.tile_w);
                let side = m.u(48.0).min(bh as f32);
                shapes.push(Shape::Bitmap {
                    x: bx as f32 + (bw as f32 - side) / 2.0,
                    y: by as f32 + (bh as f32 - side) / 2.0,
                    w: side,
                    h: side,
                    key: &o.icon,
                });
            }
        }
        if let Err(e) = surface.paint(renderer, width as u32, height.max(1) as u32, &shapes) {
            log::warn!("could not draw the window picker: {e}");
        }
    });
}

/// Brings the window of tile `i` to the front and closes the picker.
fn pick(i: usize) {
    let Some(Some(window)) = with(|o| o.tiles.get(i).map(|t| t.window)) else {
        return;
    };
    shell_apps::activate(window);
    close();
}

/// Asks the window of tile `i` to close and takes its tile away. The window may ask
/// to save first; if it stays, it is still on the bar and the picker can show it again.
fn close_tile(i: usize) {
    let closed = with(|o| {
        if i >= o.tiles.len() {
            return None;
        }
        let window = o.tiles.remove(i).window;
        let n = o.tiles.len();
        o.selected = o.selected.map(|s| s.min(n.saturating_sub(1)));
        o.hover = None;
        Some((window, n == 0))
    })
    .flatten();
    let Some((window, empty)) = closed else {
        return;
    };
    shell_apps::close(window);
    if empty {
        close();
    } else {
        refresh();
    }
}

fn spot_at(lparam: LPARAM) -> Option<Spot> {
    let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    with(|o| Metrics { s: o.scale }.spot(x, y, o.tiles.len(), o.size, o.tile_w)).flatten()
}

pub unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => {
            if with(|o| o.mode) == Some(Mode::Preview) {
                LRESULT(MA_NOACTIVATE as isize)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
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
        WM_TIMER => {
            if wparam.0 == TIMER_LEAVE {
                let _ = unsafe { KillTimer(Some(hwnd), TIMER_LEAVE) };
                close_if_left();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            let step = |delta: isize| {
                with(|o| {
                    let n = o.tiles.len() as isize;
                    let from = o.selected.map_or(-1, |s| s as isize);
                    o.selected = Some((from + delta).rem_euclid(n) as usize);
                });
                with(paint);
            };
            let selected = || with(|o| o.selected).flatten();
            match key {
                k if k == VK_ESCAPE.0 => {
                    close();
                }
                k if k == VK_RETURN.0 => {
                    if let Some(i) = selected() {
                        pick(i);
                    }
                }
                k if k == VK_DELETE.0 => {
                    if let Some(i) = selected() {
                        close_tile(i);
                    }
                }
                k if k == VK_RIGHT.0 || k == VK_DOWN.0 || k == VK_TAB.0 => step(1),
                k if k == VK_LEFT.0 || k == VK_UP.0 => step(-1),
                _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let spot = spot_at(lparam);
            let changed = with(|o| {
                // Back on the preview: keep it.
                let _ = unsafe { KillTimer(Some(hwnd), TIMER_LEAVE) };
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
            leave_soon();
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            match spot_at(lparam) {
                Some(Spot::Tile(i)) => pick(i),
                Some(Spot::Close(i)) => close_tile(i),
                None => {}
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
