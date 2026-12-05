//! The launcher (T16–T20): a search window on the active monitor, opened by the
//! launcher shortcut or the start button. It finds installed apps, settings pages,
//! commands and script commands, ranks what you open most first, and hands
//! anything else to Claude.
//!
//! The window, its query and its results exist only while it is open (D7); closing
//! it drops them. Icons are kept: once the index is built the worker loads every
//! entry's icon in the background, so searching shows them at once, and icons for
//! the rows on screen jump that queue. The index of things to find is small and
//! kept, so the window shows results at once; a worker thread rebuilds it at start
//! and when the launcher opens after a while, so new apps and scripts appear without
//! watching any folder.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use menyou_core::apps::Pixels;
use menyou_core::search::{self, Entry, History, Kind};
use menyou_launcher::{Places, Ran};
use menyou_render::{Align, Color, Fill, Renderer, Shape, Surface, Tint};
use menyou_shell::{clipboard, icons, monitors};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_NEXT, VK_PRIOR, VK_RETURN, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, PostMessageW, SW_SHOW,
    SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE,
    WM_APP, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub const CLASS: PCWSTR = w!("MenYou.Launcher");
/// Posted to the launcher window to close it outside the message that asked.
const WM_DISMISS: u32 = WM_APP + 20;
/// The Settings app, whose icon settings pages show.
const SETTINGS_APP: &str =
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
/// Results shown at once; the rest scroll.
const ROWS: usize = 8;
/// The index is rebuilt when the launcher opens this long after the last build.
const REINDEX_AFTER: Duration = Duration::from_secs(30);
/// The longest query kept.
const MAX_QUERY: usize = 200;
/// Prefix of the launcher's icon bitmaps.
pub const ICON_PREFIX: &str = "launcher:";

/// Dark grey over the glass, a little denser than the bar's so text stays readable.
const TINT: Tint = Tint {
    rgb: 0x202020,
    opacity: 0.82,
};
const WHITE: u32 = 0xFFFFFF;
const TEXT: Color = Color::new(WHITE, 1.0);
const QUIET: Color = Color::new(WHITE, 0.55);
const SELECTED: Color = Color::new(WHITE, 0.10);
const HOVER: Color = Color::new(WHITE, 0.05);
const LINE: Color = Color::new(WHITE, 0.08);

/// Lengths at 100% scaling.
const WIDTH: f32 = 680.0;
const SEARCH_H: f32 = 56.0;
const ROW_H: f32 = 44.0;
const PAD: f32 = 8.0;
const ICON: f32 = 24.0;

enum Job {
    Index(PathBuf),
    /// An icon a row on screen needs now.
    Icon(IconJob),
    /// Icons to load when nothing more urgent is waiting.
    Preload(Vec<IconJob>),
}

struct IconJob {
    key: String,
    target: String,
    side: u32,
}

/// The icon side for a monitor of this DPI.
fn icon_side(dpi: u32) -> u32 {
    Metrics {
        s: dpi as f32 / 96.0,
    }
    .u(ICON) as u32
}

/// What an entry's icon is drawn from, and its bitmap key at `side`.
fn icon_of(
    e: &Entry,
    side: u32,
    places: &Places,
    claude: Option<&String>,
) -> Option<(String, String)> {
    let target = match e.kind {
        Kind::App => e.id.clone(),
        Kind::Setting => SETTINGS_APP.to_owned(),
        Kind::Script => menyou_launcher::scripts::file_of(&e.id)
            .map(|f| places.scripts.join(f).to_string_lossy().into_owned())?,
        Kind::Ask => claude?.clone(),
        Kind::Command => return None,
    };
    let key = format!("{ICON_PREFIX}{side}:{}", target.to_lowercase());
    Some((key, target))
}

/// Loaded icons by bitmap key; `None` when the shell had none.
type Icons = Arc<Mutex<Vec<(String, Option<Pixels>)>>>;

/// The launcher's worker thread and what it hands back.
struct Worker {
    jobs: Sender<Job>,
    entries: Arc<Mutex<Option<Vec<Entry>>>>,
    icons: Icons,
}

/// The window while it is open.
struct Open {
    hwnd: HWND,
    surface: Option<Surface>,
    scale: f32,
    size: (i32, i32),
    query: String,
    /// The first half of a character typed as two UTF-16 units.
    high: Option<u16>,
    results: Vec<Entry>,
    selected: usize,
    scroll: usize,
    hover: Option<usize>,
    /// A short note in the search line, such as "Copied".
    notice: Option<&'static str>,
}

struct State {
    worker: Option<Worker>,
    entries: Vec<Entry>,
    indexed: Option<Instant>,
    history: History,
    history_path: Option<PathBuf>,
    places: Places,
    /// The control window, told when the worker has something and when to quit.
    control: HWND,
    open: Option<Open>,
    /// Icon keys already asked of the worker; their bitmaps outlive the window.
    asked: HashSet<String>,
    /// Why the launcher's shortcut does not work, shown when the launcher opens.
    hotkey_problem: Option<String>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Runs `f` on the state, or does nothing while it is busy (a window message that
/// arrives inside another launcher call).
fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Sets the launcher up and starts building its index. `index` and `icons` are
/// posted to `control` when the worker has results.
pub fn init(control: HWND, index: u32, icons: u32, config: &Path) {
    let dir = config.parent().unwrap_or(Path::new("."));
    let places = Places {
        config: config.to_path_buf(),
        scripts: dir.join("scripts"),
    };
    let history_path = std::env::var_os("LOCALAPPDATA").map(|d| {
        PathBuf::from(d)
            .join("menyou")
            .join("launcher-history.json")
    });
    let history = history_path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| History::from_json(&t))
        .unwrap_or_default();
    let worker = start_worker(control, index, icons);
    if let Some(w) = &worker {
        let _ = w.jobs.send(Job::Index(places.scripts.clone()));
    }
    STATE.set(Some(State {
        worker,
        entries: Vec::new(),
        indexed: None,
        history,
        history_path,
        places,
        control,
        open: None,
        asked: HashSet::new(),
        hotkey_problem: None,
    }));
}

/// Closes the launcher and stops its worker, before the renderer goes.
pub fn release() {
    close();
    STATE.take();
}

/// Notes why the launcher's shortcut could not be registered, or that it was.
pub fn set_hotkey_problem(problem: Option<String>) {
    with(|s| s.hotkey_problem = problem);
}

pub fn is_open() -> bool {
    with(|s| s.open.is_some()).unwrap_or(false)
}

/// Opens the launcher, or closes it when it is open.
pub fn toggle() {
    if is_open() {
        close();
    } else {
        show();
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn show() {
    let Some(()) = with(|s| {
        if s.indexed.is_some_and(|t| t.elapsed() > REINDEX_AFTER)
            && let Some(w) = &s.worker
        {
            let _ = w.jobs.send(Job::Index(s.places.scripts.clone()));
            s.indexed = None;
        }
    }) else {
        return;
    };
    let Some(monitor) = monitors::active() else {
        return;
    };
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
            w!("MenYou launcher"),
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
            log::error!("could not open the launcher: {e}");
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
                log::error!("could not give the launcher its glass: {e}");
                None
            })
    });
    let scale = monitor.dpi as f32 / 96.0;
    let width = (WIDTH * scale).round() as i32;
    let rect = monitor.rect;
    let x = rect.left + (rect.right - rect.left - width) / 2;
    let y = rect.top + (rect.bottom - rect.top) / 4;
    with(|s| {
        s.open = Some(Open {
            hwnd,
            surface,
            scale,
            size: (width, 0),
            query: String::new(),
            high: None,
            results: Vec::new(),
            selected: 0,
            scroll: 0,
            hover: None,
            notice: None,
        });
        rerank(s);
    });
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width, 1, SWP_NOACTIVATE);
    }
    refresh();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Closes the window. Its icons stay loaded, so the next open shows them at once:
/// asking the shell for them again on every open is what made them late.
pub fn close() {
    let Some(open) = with(|s| s.open.take()).flatten() else {
        return;
    };
    let Open { hwnd, surface, .. } = open;
    drop(surface);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// Queues every entry's icon, at each monitor's size, behind any urgent ones.
fn preload_icons(s: &State) {
    let Some(worker) = &s.worker else { return };
    let mut sides: Vec<u32> = monitors::all().iter().map(|m| icon_side(m.dpi)).collect();
    sides.sort_unstable();
    sides.dedup();
    let claude = claude_app(&s.entries).map(|e| e.id.clone());
    let claude = claude.as_ref();
    let mut seen = HashSet::new();
    let jobs: Vec<IconJob> = sides
        .iter()
        .flat_map(|&side| {
            s.entries
                .iter()
                .filter_map(move |e| icon_of(e, side, &s.places, claude))
                .map(move |(key, target)| IconJob { key, target, side })
        })
        .filter(|job| seen.insert(job.key.clone()))
        .collect();
    let _ = worker.jobs.send(Job::Preload(jobs));
}

/// The worker rebuilt the index.
pub fn on_index() {
    let fresh = with(|s| {
        let entries = s
            .worker
            .as_ref()
            .and_then(|w| w.entries.lock().ok()?.take());
        let Some(entries) = entries else { return false };
        log::info!("launcher index: {} entries", entries.len());
        s.entries = entries;
        s.indexed = Some(Instant::now());
        preload_icons(s);
        if s.open.is_some() {
            rerank(s);
            true
        } else {
            false
        }
    });
    if fresh == Some(true) {
        refresh();
    }
}

/// The worker loaded icons.
pub fn on_icons() {
    let loaded = with(|s| {
        s.worker
            .as_ref()
            .and_then(|w| w.icons.lock().ok().map(|mut l| std::mem::take(&mut *l)))
            .unwrap_or_default()
    })
    .unwrap_or_default();
    // Kept even when the window has closed meanwhile: their keys are marked as asked.
    if loaded.is_empty() {
        return;
    }
    crate::app::with_renderer(|r| {
        if let Some(painter) = r.and_then(Renderer::painter) {
            for (key, pixels) in &loaded {
                if let Some(pixels) = pixels
                    && let Err(e) = painter.add_bitmap(key, pixels)
                {
                    log::debug!("could not keep a launcher icon: {e}");
                }
            }
        }
    });
    refresh();
}

/// Runs what a `shortcuts` entry names.
pub fn run_shortcut(run: &str) {
    // Run outside the state: opening things can show dialogs that pump messages.
    let Some(places) = with(|s| s.places.clone()) else {
        return;
    };
    match menyou_launcher::run(run, false, &places) {
        Ran::Quit => quit(),
        Ran::Terminal => crate::app::toggle_terminal(),
        _ => {}
    }
}

fn quit() {
    if let Some(control) = with(|s| s.control) {
        let _ = unsafe { PostMessageW(Some(control), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// Ranks the entries for the query again, adding the "Ask Claude" row.
fn rerank(s: &mut State) {
    let Some(open) = s.open.as_mut() else { return };
    let ranked = search::rank(&s.entries, &open.query, &s.history, now());
    open.results = ranked.into_iter().map(|i| s.entries[i].clone()).collect();
    // The Claude app when it is installed, else claude.ai.
    let desktop = claude_app(&s.entries).is_some();
    open.results
        .extend(menyou_launcher::ask_claude(&open.query, desktop));
    open.selected = 0;
    open.scroll = 0;
    open.hover = None;
}

/// The installed Claude app, whose icon the "Ask Claude" row shows.
fn claude_app(entries: &[Entry]) -> Option<&Entry> {
    entries
        .iter()
        .find(|e| e.kind == Kind::App && e.name.eq_ignore_ascii_case("claude"))
}

/// Lengths for one open window.
struct Metrics {
    s: f32,
}

impl Metrics {
    fn u(&self, px: f32) -> f32 {
        (px * self.s).round()
    }

    fn list_top(&self) -> f32 {
        self.u(SEARCH_H) + 1.0 + self.u(PAD)
    }

    fn height(&self, rows: usize) -> i32 {
        let list = self.u(PAD) + rows as f32 * self.u(ROW_H) + self.u(PAD) + 1.0;
        (self.u(SEARCH_H) + list) as i32
    }
}

/// The line shown when there are no results.
fn hint(s: &State, open: &Open) -> Option<String> {
    if !open.results.is_empty() {
        return None;
    }
    Some(if let Some(problem) = &s.hotkey_problem {
        problem.clone()
    } else if s.entries.is_empty() {
        "Finding your apps\u{2026}".to_owned()
    } else {
        "Type to search apps, settings, commands and scripts".to_owned()
    })
}

/// Resizes the window to its results and draws it.
fn refresh() {
    let Some(Some((hwnd, width, height, resize))) = with(|s| {
        let open = s.open.as_ref()?;
        let m = Metrics { s: open.scale };
        let rows = open.results.len().clamp(1, ROWS);
        let height = m.height(rows);
        Some((open.hwnd, open.size.0, height, open.size.1 != height))
    }) else {
        return;
    };
    if resize {
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                width,
                height,
                SWP_NOACTIVATE | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE,
            );
        }
        with(|s| {
            if let Some(open) = s.open.as_mut() {
                open.size.1 = height;
            }
        });
    }
    with(paint);
}

fn paint(s: &mut State) {
    let Some(open) = s.open.as_ref() else { return };
    let m = Metrics { s: open.scale };
    let (width, height) = open.size;
    let w = width as f32;
    let accent = crate::app::accent();
    let hint = hint(s, open);
    let side = m.u(ICON) as u32;
    let claude = claude_app(&s.entries).map(|e| e.id.clone());
    let visible: Vec<(usize, &Entry)> = open
        .results
        .iter()
        .enumerate()
        .skip(open.scroll)
        .take(ROWS)
        .collect();
    let icons: Vec<Option<(String, String)>> = visible
        .iter()
        .map(|(_, e)| icon_of(e, side, &s.places, claude.as_ref()))
        .collect();
    if let Some(worker) = &s.worker {
        for (key, target) in icons.iter().flatten() {
            // Asked even when it is queued for preload: the worker skips keys it has
            // done, and otherwise this moves the icon ahead of the preload queue.
            if s.asked.insert(key.clone()) {
                let _ = worker.jobs.send(Job::Icon(IconJob {
                    key: key.clone(),
                    target: target.clone(),
                    side,
                }));
            }
        }
    }
    crate::app::with_renderer(|renderer| {
        let (Some(renderer), Some(surface)) = (renderer, open.surface.as_ref()) else {
            return;
        };
        let painter = renderer.painter();
        let mut shapes: Vec<Shape> = Vec::with_capacity(8 + ROWS * 6);
        // The search line.
        let query_size = m.u(18.0);
        let left = m.u(20.0);
        let (query_text, query_color) = if open.query.is_empty() {
            ("Search apps, settings, commands and scripts", QUIET)
        } else {
            (open.query.as_str(), TEXT)
        };
        shapes.push(Shape::Text {
            x: left,
            y: 0.0,
            w: w - 2.0 * left,
            h: m.u(SEARCH_H),
            text: query_text,
            size: query_size,
            weight: 400,
            align: Align::Left,
            color: query_color,
        });
        let typed = if open.query.is_empty() {
            0.0
        } else {
            painter.map_or(0.0, |p| p.text_width(&open.query, query_size, 400))
        };
        let caret_h = m.u(22.0);
        shapes.push(Shape::Rect {
            x: (left + typed).min(w - left),
            y: ((m.u(SEARCH_H) - caret_h) / 2.0).round(),
            w: m.u(1.5).max(1.0),
            h: caret_h,
            radius: 0.0,
            color: Color::new(accent, 1.0),
        });
        if let Some(notice) = open.notice {
            shapes.push(Shape::Text {
                x: left,
                y: 0.0,
                w: w - 2.0 * left,
                h: m.u(SEARCH_H),
                text: notice,
                size: m.u(12.0),
                weight: 400,
                align: Align::Right,
                color: QUIET,
            });
        }
        shapes.push(Shape::Rect {
            x: 0.0,
            y: m.u(SEARCH_H),
            w,
            h: 1.0,
            radius: 0.0,
            color: LINE,
        });
        let top = m.list_top();
        let row_h = m.u(ROW_H);
        let pad = m.u(PAD);
        if let Some(hint) = &hint {
            shapes.push(Shape::Text {
                x: left,
                y: top,
                w: w - 2.0 * left,
                h: row_h,
                text: hint,
                size: m.u(14.0),
                weight: 400,
                align: Align::Left,
                color: QUIET,
            });
        }
        let initials: Vec<String> = visible
            .iter()
            .map(|(_, e)| {
                e.name
                    .chars()
                    .find(|c| c.is_alphanumeric())
                    .map(|c| c.to_uppercase().collect())
                    .unwrap_or_default()
            })
            .collect();
        let names: Vec<f32> = visible
            .iter()
            .map(|(_, e)| painter.map_or(0.0, |p| p.text_width(&e.name, m.u(14.0), 400)))
            .collect();
        for (k, (i, entry)) in visible.iter().enumerate() {
            let y = top + k as f32 * row_h;
            let back = if *i == open.selected {
                Some(SELECTED)
            } else if open.hover == Some(*i) {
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
                    radius: m.u(6.0),
                    color,
                });
            }
            let icon = m.u(ICON);
            let ix = pad + m.u(12.0);
            let iy = (y + (row_h - icon) / 2.0).round();
            match &icons[k] {
                Some((key, _)) if painter.is_some_and(|p| p.has_bitmap(key)) => {
                    shapes.push(Shape::Bitmap {
                        x: ix,
                        y: iy,
                        w: icon,
                        h: icon,
                        key,
                    });
                }
                _ => {
                    shapes.push(Shape::Rect {
                        x: ix,
                        y: iy,
                        w: icon,
                        h: icon,
                        radius: m.u(6.0),
                        color: Color::new(accent, 0.85),
                    });
                    shapes.push(Shape::Text {
                        x: ix,
                        y: iy,
                        w: icon,
                        h: icon,
                        text: &initials[k],
                        size: m.u(13.0),
                        weight: 600,
                        align: Align::Center,
                        color: TEXT,
                    });
                }
            }
            let tx = ix + icon + m.u(12.0);
            let label_w = m.u(90.0);
            let label_x = w - pad - m.u(12.0) - label_w;
            shapes.push(Shape::Text {
                x: tx,
                y,
                w: (label_x - tx - m.u(8.0)).max(0.0),
                h: row_h,
                text: &entry.name,
                size: m.u(14.0),
                weight: 400,
                align: Align::Left,
                color: TEXT,
            });
            if !entry.detail.is_empty() {
                let dx = tx + names[k] + m.u(10.0);
                if dx < label_x - m.u(24.0) {
                    shapes.push(Shape::Text {
                        x: dx,
                        y,
                        w: label_x - dx - m.u(8.0),
                        h: row_h,
                        text: &entry.detail,
                        size: m.u(12.0),
                        weight: 400,
                        align: Align::Left,
                        color: QUIET,
                    });
                }
            }
            shapes.push(Shape::Text {
                x: label_x,
                y,
                w: label_w,
                h: row_h,
                text: entry.kind.label(),
                size: m.u(12.0),
                weight: 400,
                align: Align::Right,
                color: QUIET,
            });
        }
        if let Err(e) = surface.paint(renderer, width as u32, height.max(1) as u32, &shapes) {
            log::warn!("could not draw the launcher: {e}");
        }
    });
}

/// Moves the selection by `delta` rows, keeping it in view.
fn select(open: &mut Open, delta: isize) {
    if open.results.is_empty() {
        return;
    }
    let last = open.results.len() as isize - 1;
    let selected = (open.selected as isize + delta).clamp(0, last) as usize;
    open.selected = selected;
    if selected < open.scroll {
        open.scroll = selected;
    } else if selected >= open.scroll + ROWS {
        open.scroll = selected + 1 - ROWS;
    }
}

/// Opens the selected result and closes the launcher.
fn run_selected(admin: bool) {
    let Some(Some(entry)) = with(|s| {
        let open = s.open.as_ref()?;
        open.results.get(open.selected).cloned()
    }) else {
        return;
    };
    close();
    let Some(places) = with(|s| s.places.clone()) else {
        return;
    };
    // Outside the state: opening things can show dialogs that pump messages.
    let ran = menyou_launcher::run(&entry.id, admin, &places);
    if ran == Ran::Quit {
        quit();
        return;
    }
    if ran == Ran::Terminal {
        crate::app::toggle_terminal();
    }
    if matches!(ran, Ran::Done | Ran::Terminal) && entry.kind != Kind::Ask {
        with(|s| {
            s.history.record(&entry.id, now());
            if let Some(path) = &s.history_path
                && let Err(e) = std::fs::write(path, s.history.to_json())
            {
                log::warn!(
                    "could not save the launcher history to {}: {e}",
                    path.display()
                );
            }
        });
    }
}

fn row_at(y: i32) -> Option<usize> {
    with(|s| {
        let open = s.open.as_ref()?;
        let m = Metrics { s: open.scale };
        let y = y as f32 - m.list_top();
        if y < 0.0 {
            return None;
        }
        let i = open.scroll + (y / m.u(ROW_H)) as usize;
        (i < open.results.len() && i < open.scroll + ROWS).then_some(i)
    })
    .flatten()
}

fn key_down(key: u16) -> bool {
    unsafe { GetKeyState(i32::from(key)) < 0 }
}

/// A character typed into the search line.
fn typed(unit: u16) {
    let changed = with(|s| {
        let Some(open) = s.open.as_mut() else {
            return false;
        };
        open.notice = None;
        match unit {
            0x08 => {
                open.query.pop();
            }
            // Ctrl+Backspace: the last word.
            0x7F => {
                let kept = open.query.trim_end().len();
                open.query.truncate(kept);
                let start = open.query.rfind(char::is_whitespace).map_or(0, |i| i + 1);
                open.query.truncate(start);
            }
            // Ctrl+V.
            0x16 => {
                if let Some(text) = clipboard::text(open.hwnd) {
                    let line = text.lines().next().unwrap_or("").trim();
                    open.query.push_str(line);
                }
            }
            0xD800..=0xDBFF => {
                open.high = Some(unit);
                return false;
            }
            0xDC00..=0xDFFF => {
                let Some(high) = open.high.take() else {
                    return false;
                };
                open.query
                    .extend(char::decode_utf16([high, unit]).filter_map(Result::ok));
            }
            u if u < 0x20 => return false,
            u => open.query.extend(char::from_u32(u32::from(u))),
        }
        if open.query.chars().count() > MAX_QUERY {
            open.query = open.query.chars().take(MAX_QUERY).collect();
        }
        rerank(s);
        true
    });
    if changed == Some(true) {
        refresh();
    }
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
                // Clicking elsewhere closes it, as the Start menu does.
                let _ = unsafe { PostMessageW(Some(hwnd), WM_DISMISS, WPARAM(0), LPARAM(0)) };
            }
            LRESULT(0)
        }
        WM_DISMISS | WM_CLOSE => {
            if with(|s| s.open.as_ref().is_some_and(|o| o.hwnd == hwnd)) == Some(true) {
                close();
            }
            LRESULT(0)
        }
        WM_CHAR => {
            typed(wparam.0 as u16);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            let ctrl = key_down(VK_CONTROL.0);
            let shift = key_down(VK_SHIFT.0);
            let moved = |delta: isize| {
                with(|s| s.open.as_mut().map(|o| select(o, delta)));
                refresh();
            };
            match key {
                k if k == VK_ESCAPE.0 => {
                    let cleared = with(|s| {
                        let open = s.open.as_mut()?;
                        if open.query.is_empty() {
                            return Some(false);
                        }
                        open.query.clear();
                        rerank(s);
                        Some(true)
                    })
                    .flatten();
                    match cleared {
                        Some(true) => refresh(),
                        _ => close(),
                    }
                }
                k if k == VK_RETURN.0 => run_selected(ctrl),
                k if k == VK_DOWN.0 => moved(1),
                k if k == VK_UP.0 => moved(-1),
                k if k == VK_NEXT.0 => moved(ROWS as isize),
                k if k == VK_PRIOR.0 => moved(-(ROWS as isize)),
                // Ctrl+Shift+C: the result's id, for a `shortcuts` entry.
                k if k == u16::from(b'C') && ctrl && shift => {
                    with(|s| {
                        if let Some(open) = s.open.as_mut()
                            && let Some(entry) = open.results.get(open.selected)
                        {
                            open.notice = if clipboard::set_text(open.hwnd, &entry.id) {
                                Some("Copied its ID for shortcuts")
                            } else {
                                Some("Could not copy")
                            };
                        }
                    });
                    refresh();
                }
                _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let row = row_at(((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32);
            let changed = with(|s| {
                s.open
                    .as_mut()
                    .is_some_and(|o| std::mem::replace(&mut o.hover, row) != row)
            });
            if changed == Some(true) {
                refresh();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(row) = row_at(((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32) {
                with(|s| {
                    if let Some(open) = s.open.as_mut() {
                        open.selected = row;
                    }
                });
                run_selected(key_down(VK_CONTROL.0));
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16;
            let steps = -(delta as isize) / 120;
            if steps != 0 {
                with(|s| s.open.as_mut().map(|o| select(o, steps)));
                refresh();
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn start_worker(control: HWND, index: u32, icon_message: u32) -> Option<Worker> {
    let (jobs, rx) = mpsc::channel();
    let entries = Arc::new(Mutex::new(None));
    let icons = Arc::new(Mutex::new(Vec::new()));
    let (out_entries, out_icons) = (entries.clone(), icons.clone());
    let raw = control.0 as isize;
    let spawned = std::thread::Builder::new()
        .name("launcher".into())
        .stack_size(256 * 1024)
        .spawn(move || work(&rx, &out_entries, &out_icons, raw, index, icon_message));
    match spawned {
        Ok(_) => Some(Worker {
            jobs,
            entries,
            icons,
        }),
        Err(e) => {
            log::error!("could not start the launcher thread: {e}");
            None
        }
    }
}

/// The launcher's worker: builds the index and loads icons, one job at a time.
fn work(
    jobs: &Receiver<Job>,
    entries: &Mutex<Option<Vec<Entry>>>,
    icons: &Mutex<Vec<(String, Option<Pixels>)>>,
    control: isize,
    index: u32,
    icon_message: u32,
) {
    // SAFETY: COM for the shell on this thread, left when it ends.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let post = |message: u32| {
        let window = HWND(control as *mut std::ffi::c_void);
        // SAFETY: posting to the control window; fails harmlessly once it is gone.
        let _ = unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) };
    };
    // Icons waiting to preload, and keys already loaded (or found to have none).
    let mut preload: VecDeque<IconJob> = VecDeque::new();
    let mut done: HashSet<String> = HashSet::new();
    loop {
        // Anything sent comes before the preload queue, so icons on screen are not
        // stuck behind hundreds of others.
        let job = match jobs.try_recv() {
            Ok(job) => job,
            Err(TryRecvError::Disconnected) => break,
            Err(TryRecvError::Empty) => match preload.pop_front() {
                Some(icon) => Job::Icon(icon),
                None => match jobs.recv() {
                    Ok(job) => job,
                    Err(_) => break,
                },
            },
        };
        match job {
            Job::Index(scripts) => {
                let started = Instant::now();
                let mut found = menyou_launcher::apps::entries();
                found.extend(menyou_launcher::fixed_entries(&scripts));
                log::debug!("launcher index built in {:?}", started.elapsed());
                if let Ok(mut slot) = entries.lock() {
                    *slot = Some(found);
                }
                post(index);
            }
            Job::Preload(icons) => {
                preload.extend(icons.into_iter().filter(|i| !done.contains(&i.key)));
            }
            Job::Icon(IconJob { key, target, side }) => {
                if !done.insert(key.clone()) {
                    continue;
                }
                let pixels = icons::of_app(&target, side)
                    .inspect_err(|e| log::debug!("no launcher icon for {target}: {e}"))
                    .ok();
                if let Ok(mut done) = icons.lock() {
                    done.push((key, pixels));
                }
                post(icon_message);
            }
        }
    }
    if com {
        // SAFETY: pairs with the CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
}
