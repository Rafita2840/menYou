//! The running app: one hidden control window, one bar window per monitor, and the
//! message loop (T02, T03). The bars show the start button, the apps and the clock
//! (T09–T13), redrawn only when something on them changes.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

use menyou_core::apps::{Click, same_app};
use menyou_core::config::{self, Config, StartButton};
use menyou_core::hotkey::Hotkey;
use menyou_core::layout::{Item, Placed};
use menyou_core::look::{self, Background, Style, Tone};
use menyou_core::tray::{Area, Icon, parse};
use menyou_render::{Fill, Renderer, Surface, Tint, accent_color, transparency_enabled};
use menyou_shell::appbar::{self, Edge};
use menyou_shell::apps as shell_apps;
use menyou_shell::monitors::{self, Monitor};
use menyou_shell::tray::{self, Press};
use menyou_shell::{animation, clock, desktops, launch, taskbar};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, HBRUSH};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, UnregisterHotKey, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, GetWindowRect, HMENU, HWND_TOPMOST,
    IDC_ARROW, KillTimer, LoadCursorW, MA_NOACTIVATE, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_SHOWNA,
    SWP_NOACTIVATE, SetCoalescableTimer, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NULL, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WM_TIMECHANGE, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use windows::Win32::UI::WindowsAndMessaging::{CS_DBLCLKS, WM_COPYDATA, WM_HOTKEY};

use crate::apps::Apps;
use crate::scene::{self, Clock, View};

/// `WM_MOUSELEAVE` (in the Controls part of the Windows API).
const WM_MOUSELEAVE: u32 = 0x02A3;
const CONTROL_CLASS: PCWSTR = w!("MenYou.Control");
/// Settles a burst of tray changes (animated icons) into one redraw.
const TIMER_TRAY: usize = 3;
const TRAY_SETTLE_MS: u32 = 150;
const BAR_CLASS: PCWSTR = w!("MenYou.Bar");
/// The shell's app bar notifications, sent to each bar.
const WM_APPBAR: u32 = WM_APP + 1;
/// Rebuild every bar (monitors or scaling changed). Posted, so a bar never destroys itself
/// inside its own window procedure.
const WM_REBUILD: u32 = WM_APP + 2;
/// A new config arrived from the watcher thread (in `PENDING_CONFIG`).
const WM_CONFIG: u32 = WM_APP + 3;
/// A window was shown, hidden, cloaked or brought to the front.
const WM_WINDOWS: u32 = WM_APP + 4;
/// The icon thread has icons ready.
const WM_ICONS: u32 = WM_APP + 5;
/// The launcher's worker rebuilt its index.
const WM_LAUNCHER_INDEX: u32 = WM_APP + 6;
/// The launcher's worker loaded icons.
const WM_LAUNCHER_ICONS: u32 = WM_APP + 7;
/// The launcher's worker found files.
const WM_LAUNCHER_FILES: u32 = WM_APP + 8;
/// `RegisterHotKey` ids: the launcher's, and the first of the `shortcuts`.
const HOTKEY_LAUNCHER: i32 = 1;
const HOTKEY_SHORTCUTS: i32 = 100;
/// Lists the windows once a burst of events settles.
const TIMER_APPS: usize = 1;
const SETTLE_MS: u32 = 40;
/// Fires as the minute changes.
const TIMER_CLOCK: usize = 2;
/// On a bar: the pointer has rested on an app long enough to show its previews.
const TIMER_PREVIEW: usize = 4;
const PREVIEW_MS: u32 = 400;
/// `PBT_APMRESUMEAUTOMATIC`: the PC woke up.
const RESUMED: usize = 0x12;

const MENU_QUIT: usize = 1;
const MENU_OPEN: usize = 2;
const MENU_PIN: usize = 3;
const MENU_UNPIN: usize = 4;
const MENU_CLOSE: usize = 5;
const MENU_SETTINGS: usize = 6;
/// The bar's background when Composition is unavailable (GDI, `0x00BBGGRR`).
const BAR_COLOR: u32 = 0x001C_1C1C;

struct Bar {
    hwnd: HWND,
    monitor: Monitor,
    /// The glass and content; `None` when Composition is unavailable and GDI paints the colour.
    surface: Option<Surface>,
    /// Size in pixels, from the last placement.
    size: Cell<(i32, i32)>,
    /// Where the items are, from the last drawing.
    placed: RefCell<Vec<Placed>>,
    hover: Cell<Option<Item>>,
    /// Whether `WM_MOUSELEAVE` was asked for.
    tracking: Cell<bool>,
}

/// The control window for other threads (an `HWND` isn't `Send`).
static CONTROL_RAW: AtomicIsize = AtomicIsize::new(0);
/// The latest config from the watcher, picked up on `WM_CONFIG`.
static PENDING_CONFIG: Mutex<Option<Config>> = Mutex::new(None);

thread_local! {
    /// Scrolling over the bars not yet turned into desktop switches.
    static WHEEL: Cell<menyou_core::wheel::Wheel> = Cell::new(Default::default());
    static CONFIG: RefCell<Config> = RefCell::new(Config::default());
    static CONFIG_PATH: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static CONTROL: Cell<HWND> = Cell::new(HWND::default());
    static BARS: RefCell<Vec<Bar>> = const { RefCell::new(Vec::new()) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) };
    /// Whether Windows' transparency effects are on, so the bars show glass.
    static GLASS: Cell<bool> = const { Cell::new(true) };
    static ACCENT: Cell<u32> = const { Cell::new(0x0078D4) };
    static APPS: RefCell<Option<Apps>> = const { RefCell::new(None) };
    static WATCH: RefCell<Option<shell_apps::Watch>> = const { RefCell::new(None) };
    static SHELL_MESSAGE: Cell<u32> = const { Cell::new(0) };
    static CLOCK: RefCell<Clock> = RefCell::new(Clock::default());
    static APPS_PENDING: Cell<bool> = const { Cell::new(false) };
    /// The tray icons as apps described them, and the hook that copies their messages.
    static TRAY: RefCell<Area> = RefCell::new(Area::default());
    static TRAY_HOOK: RefCell<Option<tray::Hook>> = const { RefCell::new(None) };
    static TRAY_HOST: Cell<HWND> = Cell::new(HWND::default());
    /// The size tray icons are read at: the largest any bar shows.
    static TRAY_SIDE: Cell<u32> = const { Cell::new(16) };
    static TRAY_PENDING: Cell<bool> = const { Cell::new(false) };
    /// Explorer's taskbar thread when the bars were built, to tell a real Explorer
    /// restart from apps asking for tray icons with the same broadcast.
    static EXPLORER_THREAD: Cell<Option<u32>> = const { Cell::new(None) };
    /// A double click on a tray icon was sent; the button-up after it is not a click.
    static SKIP_UP: Cell<bool> = const { Cell::new(false) };
    /// Windows' minimize animation setting before MenYou turned it off, if it did.
    static ANIMATION_BEFORE: Cell<Option<bool>> = const { Cell::new(None) };
    /// How many `shortcuts` are registered as hotkeys.
    static SHORTCUTS: Cell<i32> = const { Cell::new(0) };
}

/// Runs `f` with the compositor, if there is one.
pub(crate) fn with_renderer<T>(f: impl FnOnce(Option<&Renderer>) -> T) -> T {
    RENDERER.with_borrow(|r| f(r.as_ref()))
}

/// Whether windows show glass (Windows' transparency effects are on).
pub(crate) fn glass() -> bool {
    GLASS.get()
}

/// The accent colour, `0xRRGGBB`: the config's (`bar.accent`), else Windows'.
pub(crate) fn accent() -> u32 {
    CONFIG.with_borrow(|c| c.bar.accent.rgb(ACCENT.get()))
}

/// The accent on the bar: as `accent()`, but where it would vanish into a solid
/// background of the same colour, the text's colour instead.
fn bar_accent() -> u32 {
    let accent = accent();
    let same = CONFIG.with_borrow(|c| {
        let b = &c.bar.background;
        b.style == Style::Solid && b.color.rgb(ACCENT.get()) == accent
    });
    match (same, tone()) {
        (false, _) => accent,
        (true, Tone::Light) => 0xFFFFFF,
        (true, Tone::Dark) => 0x1A1A1A,
    }
}

/// Turns Windows' minimize animation off while MenYou runs, when the config says
/// so (`bar.minimize_animation: false`), and back to what it was when it says not.
fn apply_animation() {
    let want = CONFIG.with_borrow(|c| c.bar.minimize_animation);
    if want {
        restore_animation();
        return;
    }
    if ANIMATION_BEFORE.get().is_some() {
        return;
    }
    match animation::on() {
        // Already off in Windows' own settings: nothing to change or give back.
        Some(false) => {}
        Some(true) if animation::turn_off() => {
            ANIMATION_BEFORE.set(Some(true));
            log::info!("minimize animation off while MenYou runs");
        }
        Some(true) => log::warn!("could not turn off the minimize animation"),
        None => log::warn!("could not read Windows' minimize animation setting"),
    }
}

/// Gives Windows' minimize animation back as it was before MenYou changed it.
/// Gives the launcher its keys, and watches the clipboard only while its history
/// is on.
fn apply_launcher_config() {
    let launcher = CONFIG.with_borrow(|c| c.launcher.clone());
    let was = crate::launcher::wants_clipboard();
    crate::launcher::configure(&launcher);
    let wants = crate::launcher::wants_clipboard();
    let control = CONTROL.get();
    if wants && !was {
        if !menyou_shell::clipboard::listen(control) {
            log::warn!("could not watch the clipboard; its history stays empty");
        }
    } else if was && !wants {
        menyou_shell::clipboard::stop_listening(control);
    }
}

/// Keeps Windows' startup entry in step with `start_with_windows`. `explicit` is a
/// change made while MenYou runs, as opposed to the config read at start.
fn apply_startup(on: bool, explicit: bool) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    match menyou_shell::startup::set(on, &exe, explicit) {
        Ok(()) if explicit => log::info!("start with Windows {}", if on { "on" } else { "off" }),
        Ok(()) => {}
        Err(e) => log::warn!("could not change starting with Windows: {e}"),
    }
}

fn restore_animation() {
    if let Some(before) = ANIMATION_BEFORE.take()
        && !animation::restore(before)
    {
        log::warn!("could not restore the minimize animation");
    }
}

/// The bar's background from the config (T23).
fn fill(background: &Background) -> Fill {
    let windows = ACCENT.get();
    let tint = |paint: look::Paint| Tint {
        rgb: paint.rgb(windows),
        opacity: background.opacity(),
    };
    match background.style {
        Style::Glass => Fill::Glass(tint(background.color)),
        Style::Solid => Fill::Solid(tint(background.color)),
        Style::Gradient => Fill::Gradient {
            stops: background
                .gradient()
                .into_iter()
                .map(|(paint, at)| (tint(paint), at))
                .collect(),
            vertical: background.direction == look::Direction::Vertical,
        },
        Style::Transparent => Fill::Clear,
    }
}

fn bar_fill() -> Fill {
    CONFIG.with_borrow(|c| fill(&c.bar.background))
}

/// Shows the configured background on every bar.
fn set_backgrounds() {
    let (fill, glass) = (bar_fill(), GLASS.get());
    BARS.with_borrow(|bars| {
        for surface in bars.iter().filter_map(|b| b.surface.as_ref()) {
            if let Err(e) = surface.set(&fill, glass) {
                log::warn!("could not change a bar's background: {e}");
            }
        }
    });
}

/// Light or dark text on the bars.
fn tone() -> Tone {
    CONFIG.with_borrow(|c| look::tone(c.bar.text, &c.bar.background, GLASS.get(), ACCENT.get()))
}

/// Starts MenYou and runs until it quits. Returns the process exit code.
pub fn run(config_path: PathBuf) -> i32 {
    log::info!("MenYou {} starting", env!("CARGO_PKG_VERSION"));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // The shell's window properties and virtual desktops are COM.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // One MenYou per session. The handle stays open for the life of the process.
    let _instance = unsafe { CreateMutexW(None, false, w!("Local\\MenYou.Instance")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        log::info!("MenYou is already running");
        return 0;
    }
    if taskbar::left_hidden() {
        log::warn!("the last run did not restore the taskbar; its saved state is kept");
    }

    // Whatever happens next, the taskbar comes back.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        taskbar::restore();
        default_hook(info);
    }));
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(on_console_close), true);
    }
    crate::watchdog::spawn();

    let instance: HINSTANCE = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module.into(),
        Err(e) => {
            log::error!("GetModuleHandleW: {e}");
            return 1;
        }
    };
    let control = match create_windows_classes(instance).and_then(|()| create_control(instance)) {
        Ok(hwnd) => hwnd,
        Err(e) => {
            log::error!("could not create windows: {e}");
            return 1;
        }
    };
    CONTROL.set(control);
    CONTROL_RAW.store(control.0 as isize, Ordering::Release);
    match create_hidden(instance, tray::HOST_CLASS) {
        Ok(host) => TRAY_HOST.set(host),
        Err(e) => log::warn!("no tray: {e}"),
    }
    log::info!("config: {}", config_path.display());
    CONFIG.set(crate::config_file::load_or_create(&config_path));
    CONFIG_PATH.set(config_path.clone());
    let _watcher = crate::config_file::watch(&config_path, |config| {
        if let Ok(mut slot) = PENDING_CONFIG.lock() {
            *slot = Some(config);
        }
        let raw = CONTROL_RAW.load(Ordering::Acquire);
        if raw != 0 {
            let control = HWND(raw as *mut std::ffi::c_void);
            let _ = unsafe { PostMessageW(Some(control), WM_CONFIG, WPARAM(0), LPARAM(0)) };
        }
    });
    TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    match Renderer::new() {
        Ok(renderer) => RENDERER.set(Some(renderer)),
        Err(e) => log::warn!("no Composition, the bars will be solid: {e}"),
    }
    GLASS.set(transparency_enabled());
    ACCENT.set(accent_color());

    let mut apps = Apps::new(control, WM_ICONS);
    CONFIG.with_borrow(|c| apps.set_pins(&c.pinned));
    apps.refresh(shell_apps::list());
    APPS.set(Some(apps));
    let watch = shell_apps::Watch::start(control, WM_WINDOWS);
    SHELL_MESSAGE.set(watch.shell_message());
    WATCH.set(Some(watch));
    tick_clock();
    crate::launcher::init(
        control,
        crate::launcher::Messages {
            index: WM_LAUNCHER_INDEX,
            icons: WM_LAUNCHER_ICONS,
            files: WM_LAUNCHER_FILES,
        },
        &config_path,
    );
    apply_launcher_config();
    register_hotkeys();

    apply_startup(CONFIG.with_borrow(|c| c.start_with_windows), false);
    taskbar::hide();
    apply_animation();
    build_bars(instance);
    start_tray();

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // WM_CLOSE already restored; this covers a quit message from anywhere else.
    WATCH.take();
    TRAY_HOOK.take();
    crate::launcher::release();
    destroy_bars();
    restore_animation();
    if taskbar::left_hidden() {
        taskbar::restore();
    }
    // Let go of the icon thread and the Direct3D device now, while every thread is
    // alive. Left to the thread-local destructors, they run inside the process's exit,
    // after Windows has stopped the device's worker threads, and the exit never ends.
    APPS.take();
    RENDERER.take();
    shell_apps::release();
    unsafe { CoUninitialize() };
    log::info!("MenYou stopped");
    log::logger().flush();
    // Everything is saved and the taskbar is back. Leave without the process-exit
    // cleanup of the system libraries MenYou loaded (Direct3D, COM, the shell): if
    // one of them waits on a thread Windows has already stopped, the exit never ends
    // and the terminal that started MenYou hangs.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    0
}

/// Whether a MenYou is running in this session.
pub fn is_running() -> bool {
    unsafe { FindWindowW(CONTROL_CLASS, None) }.is_ok_and(|h| !h.is_invalid())
}

/// `menyou --quit`: asks the running MenYou to quit, as the bar's menu does.
pub fn quit_running() -> i32 {
    match unsafe { FindWindowW(CONTROL_CLASS, None) } {
        Ok(hwnd) if !hwnd.is_invalid() => {
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            0
        }
        _ => {
            eprintln!("MenYou is not running.");
            1
        }
    }
}

fn create_windows_classes(instance: HINSTANCE) -> windows::core::Result<()> {
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW)? };
    let control = WNDCLASSW {
        lpfnWndProc: Some(control_proc),
        hInstance: instance,
        lpszClassName: CONTROL_CLASS,
        ..Default::default()
    };
    let host = WNDCLASSW {
        lpfnWndProc: Some(tray_proc),
        hInstance: instance,
        lpszClassName: tray::HOST_CLASS,
        ..Default::default()
    };
    let bar = WNDCLASSW {
        lpfnWndProc: Some(bar_proc),
        hInstance: instance,
        lpszClassName: BAR_CLASS,
        hCursor: cursor,
        // Tray icons tell a double click from two clicks.
        style: CS_DBLCLKS,
        hbrBackground: HBRUSH(
            unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(BAR_COLOR)) }.0,
        ),
        ..Default::default()
    };
    let picker = WNDCLASSW {
        lpfnWndProc: Some(crate::picker::proc),
        hInstance: instance,
        lpszClassName: crate::picker::CLASS,
        hCursor: cursor,
        hbrBackground: HBRUSH(
            unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(BAR_COLOR)) }.0,
        ),
        ..Default::default()
    };
    let launcher = WNDCLASSW {
        lpfnWndProc: Some(crate::launcher::proc),
        hInstance: instance,
        lpszClassName: crate::launcher::CLASS,
        hCursor: cursor,
        hbrBackground: HBRUSH(
            unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(BAR_COLOR)) }.0,
        ),
        ..Default::default()
    };
    unsafe {
        if RegisterClassW(&control) == 0
            || RegisterClassW(&bar) == 0
            || RegisterClassW(&host) == 0
            || RegisterClassW(&launcher) == 0
            || RegisterClassW(&picker) == 0
        {
            return Err(windows::core::Error::from_thread());
        }
    }
    Ok(())
}

/// A hidden top-level window (not message-only, so it gets broadcasts such as
/// `TaskbarCreated`, display changes and the end of the session).
fn create_control(instance: HINSTANCE) -> windows::core::Result<HWND> {
    create_hidden(instance, CONTROL_CLASS)
}

/// A hidden top-level window of `class`; top-level so `FindWindow` finds it.
fn create_hidden(instance: HINSTANCE, class: PCWSTR) -> windows::core::Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            w!("MenYou"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

fn edge() -> Edge {
    CONFIG.with_borrow(|c| match c.bar.position {
        config::Edge::Bottom => Edge::Bottom,
        config::Edge::Top => Edge::Top,
    })
}

fn build_bars(instance: HINSTANCE) {
    let monitors = monitors::all();
    let mut bars = Vec::with_capacity(monitors.len());
    let composed = RENDERER.with_borrow(|r| r.is_some());
    let mut ex_style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    if composed {
        // DWM draws only our visuals; no GDI surface to keep in memory.
        ex_style |= WS_EX_NOREDIRECTIONBITMAP;
    }
    for monitor in monitors {
        let created = unsafe {
            CreateWindowExW(
                ex_style,
                BAR_CLASS,
                w!("MenYou"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        };
        let hwnd = match created {
            Ok(hwnd) => hwnd,
            Err(e) => {
                log::error!("could not create a bar: {e}");
                continue;
            }
        };
        if !appbar::register(hwnd, WM_APPBAR) {
            log::warn!("the shell refused an app bar; maximized windows may cover the bar");
        }
        let surface = RENDERER.with_borrow(|r| {
            r.as_ref()
                .map(|r| r.attach(hwnd, &bar_fill(), GLASS.get()))
                .transpose()
                .unwrap_or_else(|e| {
                    log::error!("could not give a bar its glass: {e}");
                    None
                })
        });
        let bar = Bar {
            hwnd,
            monitor,
            surface,
            size: Cell::new((0, 0)),
            placed: RefCell::new(Vec::new()),
            hover: Cell::new(None),
            tracking: Cell::new(false),
        };
        place(&bar);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNA);
        }
        bars.push(bar);
    }
    log::info!("{} bar(s) on {:?} edge", bars.len(), edge());
    let height = CONFIG.with_borrow(|c| c.bar.height);
    let largest = bars
        .iter()
        .map(|b| b.monitor.scale(height))
        .max()
        .unwrap_or(48);
    TRAY_SIDE.set(scene::tray_side(largest));
    BARS.set(bars);
    EXPLORER_THREAD.set(tray::explorer_thread());
    paint_all();
}

fn place(bar: &Bar) {
    let height = CONFIG.with_borrow(|c| c.bar.height);
    let rc = appbar::place(
        bar.hwnd,
        bar.monitor.rect,
        edge(),
        bar.monitor.scale(height),
    );
    let size = (rc.right - rc.left, rc.bottom - rc.top);
    unsafe {
        let _ = SetWindowPos(
            bar.hwnd,
            Some(HWND_TOPMOST),
            rc.left,
            rc.top,
            size.0,
            size.1,
            SWP_NOACTIVATE,
        );
    }
    if bar.size.replace(size) != size {
        paint(bar);
    }
}

/// Draws one bar from the current state, asking for any icons it lacks.
fn paint(bar: &Bar) {
    let (width, height) = bar.size.get();
    if width <= 0 || height <= 0 {
        return;
    }
    let side = scene::icon_side(height);
    APPS.with_borrow_mut(|apps| {
        let Some(apps) = apps.as_mut() else { return };
        apps.want_icons(side);
        RENDERER.with_borrow(|renderer| {
            let (Some(renderer), Some(surface)) = (renderer.as_ref(), bar.surface.as_ref()) else {
                return;
            };
            let tray_keys: Vec<String> = tray_visible().iter().map(|i| i.key.text()).collect();
            CLOCK.with_borrow(|clock| {
                let view = View {
                    alignment: CONFIG.with_borrow(|c| c.bar.alignment),
                    slots: &apps.slots,
                    hover: bar.hover.get(),
                    clock,
                    accent: bar_accent(),
                    tray: &tray_keys,
                    tone: tone(),
                    shadow: CONFIG.with_borrow(|c| c.bar.background.style == Style::Transparent),
                    window_count: CONFIG.with_borrow(|c| c.bar.window_count),
                };
                let placed = scene::paint(renderer, surface, width, height, &view);
                bar.placed.replace(placed);
            });
        });
    });
}

fn paint_all() {
    BARS.with_borrow(|bars| bars.iter().for_each(paint));
}

fn destroy_bars() {
    // The picker points at a bar's button.
    crate::picker::close();
    for bar in BARS.take() {
        let Bar { hwnd, surface, .. } = bar;
        // Detach the visuals before their window goes.
        drop(surface);
        appbar::unregister(hwnd);
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Rebuilds only when the monitors really differ from what the bars were built for.
/// A new bar window can itself raise WM_DPICHANGED while it is placed; rebuilding
/// unconditionally on that loops forever and leaks every cycle.
fn rebuild_if_monitors_changed() {
    let now = monitors::all();
    let same = BARS.with_borrow(|bars| {
        bars.len() == now.len()
            && bars.iter().zip(&now).all(|(b, m)| {
                b.monitor.handle == m.handle && b.monitor.dpi == m.dpi && b.monitor.rect == m.rect
            })
    });
    if !same {
        rebuild();
    }
}

fn rebuild() {
    destroy_bars();
    if let Ok(module) = unsafe { GetModuleHandleW(None) } {
        build_bars(module.into());
    }
}

/// Lists the windows again soon, once a burst of events settles.
fn apps_soon() {
    if APPS_PENDING.replace(true) {
        return;
    }
    let set = unsafe { SetCoalescableTimer(Some(CONTROL.get()), TIMER_APPS, SETTLE_MS, None, 0) };
    if set == 0 {
        APPS_PENDING.set(false);
        refresh_apps();
    }
}

fn refresh_apps() {
    // Listed outside the borrow: see `Apps::refresh`.
    let found = shell_apps::list();
    let changed = APPS.with_borrow_mut(|apps| apps.as_mut().is_some_and(|a| a.refresh(found)));
    if changed {
        after_apps_changed();
    }
}

fn after_apps_changed() {
    APPS.with_borrow_mut(|apps| {
        if let Some(apps) = apps.as_mut() {
            apps.forget_unused();
            RENDERER.with_borrow(|r| {
                if let Some(painter) = r.as_ref().and_then(Renderer::painter) {
                    TRAY.with_borrow(|area| {
                        painter.retain_bitmaps(|key| {
                            key.starts_with(crate::launcher::ICON_PREFIX)
                                || apps.needs(key)
                                || area.icons.iter().any(|i| i.key.text() == key)
                        });
                    });
                }
            });
        }
    });
    crate::picker::windows_changed();
    paint_all();
}

/// Brings up the quick terminal (T30): starts it when none of its windows is open,
/// minimizes it when one is in front, else brings the latest one to the front.
pub(crate) fn toggle_terminal() {
    let command = CONFIG.with_borrow(|c| c.terminal.trim().to_owned());
    let command = if command.is_empty() {
        let installed = std::env::var_os("LOCALAPPDATA").is_some_and(|d| {
            std::path::Path::new(&d)
                .join(r"Microsoft\WindowsApps\wt.exe")
                .exists()
        });
        menyou_core::terminal::default_command(installed).to_owned()
    } else {
        command
    };
    let (program, args) = menyou_core::terminal::split(&command);
    let (windows, front) = APPS.with_borrow(|a| {
        let Some(apps) = a.as_ref() else {
            return (Vec::new(), None);
        };
        let windows: Vec<isize> = apps
            .slots
            .iter()
            .filter(|s| menyou_core::terminal::is_terminal_window(&program, &s.app))
            .flat_map(|s| s.windows.iter().copied())
            .collect();
        (windows, apps.foreground())
    });
    match windows.as_slice() {
        [] => {
            let args = (!args.is_empty()).then_some(args.as_str());
            let expanded = menyou_shell::icons::expand(&program);
            if let Err(e) = launch::execute(&expanded, args, "open", launch::Show::Normal, None) {
                log::warn!("could not start the terminal `{command}`: {e}");
            }
        }
        _ if front.is_some_and(|f| windows.contains(&f)) => {
            shell_apps::minimize(front.expect("checked"));
        }
        // The window seen last, which is usually the one used last.
        [.., last] => shell_apps::activate(*last),
    }
}

/// Reads the clock, redraws if it changed, and sets the timer for the next minute.
fn tick_clock() {
    let (time, date, left_ms) = clock::now();
    let new = Clock { time, date };
    if CLOCK.with_borrow(|c| *c != new) {
        CLOCK.set(new);
        paint_all();
    }
    // A little after the minute, so the new minute is read; tolerance lets Windows
    // fold the wake-up into others.
    unsafe {
        SetCoalescableTimer(Some(CONTROL.get()), TIMER_CLOCK, left_ms + 30, None, 50);
    }
}

unsafe extern "system" fn control_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        m if m != 0 && m == TASKBAR_CREATED.get() => {
            // The same broadcast is how tray hosts (ours, nutch's) ask apps for their
            // icons; only a new taskbar thread means Explorer restarted.
            let now = tray::explorer_thread();
            if now.is_some() && now != EXPLORER_THREAD.get() {
                // Its new taskbar is visible and our app bars are gone.
                log::info!("Explorer restarted");
                taskbar::hide();
                rebuild();
                start_tray();
            }
            LRESULT(0)
        }
        m if m != 0 && m == SHELL_MESSAGE.get() => {
            let window = lparam.0;
            let changed = APPS.with_borrow_mut(|apps| {
                let Some(apps) = apps.as_mut() else {
                    return false;
                };
                match wparam.0 {
                    shell_apps::HSHELL_FLASH => apps.flash(window),
                    shell_apps::HSHELL_WINDOWACTIVATED | shell_apps::HSHELL_RUDEAPPACTIVATED => {
                        apps.activated(window)
                    }
                    _ => false,
                }
            });
            if changed {
                after_apps_changed();
            }
            if matches!(
                wparam.0,
                shell_apps::HSHELL_WINDOWCREATED
                    | shell_apps::HSHELL_WINDOWDESTROYED
                    | shell_apps::HSHELL_WINDOWACTIVATED
                    | shell_apps::HSHELL_RUDEAPPACTIVATED
            ) {
                apps_soon();
            }
            LRESULT(0)
        }
        WM_WINDOWS => {
            apps_soon();
            LRESULT(0)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if id == HOTKEY_LAUNCHER {
                crate::launcher::toggle();
            } else if id >= HOTKEY_SHORTCUTS {
                let run = CONFIG.with_borrow(|c| {
                    c.shortcuts
                        .get((id - HOTKEY_SHORTCUTS) as usize)
                        .map(|s| s.run.clone())
                });
                if let Some(run) = run {
                    crate::launcher::run_shortcut(&run);
                }
            }
            LRESULT(0)
        }
        WM_LAUNCHER_INDEX => {
            crate::launcher::on_index();
            LRESULT(0)
        }
        WM_LAUNCHER_ICONS => {
            crate::launcher::on_icons();
            LRESULT(0)
        }
        WM_LAUNCHER_FILES => {
            crate::launcher::on_files();
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            crate::launcher::on_clipboard(hwnd);
            LRESULT(0)
        }
        WM_ICONS => {
            let loaded = APPS
                .with_borrow_mut(|apps| apps.as_mut().map(Apps::take_loaded).unwrap_or_default());
            if !loaded.is_empty() {
                RENDERER.with_borrow(|r| {
                    if let Some(painter) = r.as_ref().and_then(Renderer::painter) {
                        for l in &loaded {
                            if let Some(pixels) = &l.pixels
                                && let Err(e) = painter.add_bitmap(&l.key, pixels)
                            {
                                log::warn!("could not keep the icon of {}: {e}", l.app);
                            }
                        }
                    }
                });
                paint_all();
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_APPS => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_APPS);
            }
            APPS_PENDING.set(false);
            refresh_apps();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_TRAY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_TRAY);
            }
            TRAY_PENDING.set(false);
            after_apps_changed();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_CLOCK => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_CLOCK);
            }
            tick_clock();
            LRESULT(0)
        }
        WM_TIMECHANGE => {
            tick_clock();
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wparam.0 == RESUMED {
                tick_clock();
                apps_soon();
            }
            LRESULT(1)
        }
        WM_CONFIG => {
            let new = PENDING_CONFIG.lock().ok().and_then(|mut slot| slot.take());
            if let Some(new) = new {
                apply_config(new);
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            // Cheap to read; covers "Transparency effects" and the accent colour.
            let glass = transparency_enabled();
            let glass_changed = glass != GLASS.get();
            if glass_changed {
                log::info!("transparency effects {}", if glass { "on" } else { "off" });
                GLASS.set(glass);
                set_backgrounds();
            }
            let accent = accent_color();
            let accent_changed = ACCENT.replace(accent) != accent;
            if accent_changed && !glass_changed {
                // The background can be in Windows' accent.
                set_backgrounds();
            }
            // The text tone can follow the glass and the accent.
            if accent_changed || glass_changed {
                paint_all();
            }
            // The time or date format may have changed.
            tick_clock();
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DISPLAYCHANGE | WM_REBUILD => {
            rebuild_if_monitors_changed();
            LRESULT(0)
        }
        // Give the taskbar back as soon as Windows asks, while Explorer is still
        // fully there: by `WM_ENDSESSION` it may have saved its settings already, and
        // the next sign-in would start with auto-hide on.
        WM_QUERYENDSESSION => {
            log::info!("session may end; giving the taskbar back");
            restore_animation();
            taskbar::restore();
            LRESULT(1)
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                log::info!("session ending");
                destroy_bars();
                if taskbar::left_hidden() {
                    taskbar::restore();
                }
            } else {
                // Shutdown cancelled: MenYou keeps running, so hide it again.
                log::info!("session goes on; hiding the taskbar again");
                taskbar::hide();
                apply_animation();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            log::info!("quitting");
            CONTROL_RAW.store(0, Ordering::Release);
            WATCH.take();
            TRAY_HOOK.take();
            crate::launcher::close();
            crate::picker::close();
            destroy_bars();
            taskbar::restore();
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// A new valid config: rebuild the bars if their shape changed, else just redraw.
fn apply_config(new: Config) {
    let old = CONFIG.with_borrow(Clone::clone);
    if old == new {
        return;
    }
    log::info!("config changed");
    CONFIG.set(new.clone());
    if old.bar.minimize_animation != new.bar.minimize_animation {
        apply_animation();
    }
    if old.start_with_windows != new.start_with_windows {
        apply_startup(new.start_with_windows, true);
    }
    if old.pinned != new.pinned {
        APPS.with_borrow_mut(|apps| {
            if let Some(apps) = apps.as_mut() {
                apps.set_pins(&new.pinned);
            }
        });
        after_apps_changed();
    }
    if old.launcher != new.launcher || old.shortcuts != new.shortcuts {
        register_hotkeys();
    }
    if old.launcher != new.launcher {
        apply_launcher_config();
    }
    // The background and text colours change in place; the rest reshapes the bars.
    let shape = |c: &Config| {
        let mut bar = c.bar.clone();
        bar.background = Background::default();
        bar.text = look::Text::Auto;
        bar.accent = look::Accent::Windows;
        bar.minimize_animation = true;
        bar.window_count = config::WindowCount::Stack;
        bar
    };
    if shape(&old) != shape(&new) {
        rebuild();
    } else {
        if old.bar.background != new.bar.background {
            set_backgrounds();
        }
        paint_all();
    }
}

fn x_of(lparam: LPARAM) -> i32 {
    (lparam.0 & 0xFFFF) as u16 as i16 as i32
}

/// Runs `f` with the bar that owns `hwnd`.
fn with_bar<T>(hwnd: HWND, f: impl FnOnce(&Bar) -> T) -> Option<T> {
    BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(f))
}

fn item_at(hwnd: HWND, x: i32) -> Option<Item> {
    with_bar(hwnd, |bar| {
        menyou_core::layout::hit(&bar.placed.borrow(), x)
    })
    .flatten()
}

/// The wheel over a bar switches virtual desktops (`bar.scroll_desktops`), except
/// over the tray, whose icons may want it.
fn scroll_desktops(hwnd: HWND, lparam: LPARAM, delta: i32) {
    if !CONFIG.with_borrow(|c| c.bar.scroll_desktops) {
        return;
    }
    // The wheel's position is on the screen, not in the window.
    let mut point = windows::Win32::Foundation::POINT {
        x: (lparam.0 & 0xFFFF) as u16 as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
    };
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point);
    }
    if matches!(item_at(hwnd, point.x), Some(Item::Tray(_))) {
        return;
    }
    let mut wheel = WHEEL.get();
    let steps = wheel.add(delta);
    WHEEL.set(wheel);
    let direction = if steps > 0 {
        desktops::Direction::Next
    } else {
        desktops::Direction::Previous
    };
    for _ in 0..steps.unsigned_abs().min(4) {
        if !desktops::switch(direction) {
            log::warn!("could not switch virtual desktops");
            break;
        }
    }
}

unsafe extern "system" fn bar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APPBAR => {
            if wparam.0 == appbar::ABN_POSCHANGED {
                with_bar(hwnd, place);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            post_control(WM_REBUILD);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let item = item_at(hwnd, x_of(lparam));
            let changed = with_bar(hwnd, |bar| {
                if !bar.tracking.replace(true) {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = unsafe { TrackMouseEvent(&mut track) };
                }
                let changed = bar.hover.replace(item) != item;
                if changed {
                    paint(bar);
                }
                changed
            });
            if changed == Some(true) {
                hover_changed(hwnd, item);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let delta = i32::from(((wparam.0 >> 16) & 0xFFFF) as u16 as i16);
            // The horizontal wheel is positive to the right, the next desktop.
            let delta = if msg == WM_MOUSEHWHEEL { -delta } else { delta };
            scroll_desktops(hwnd, lparam, delta);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_bar(hwnd, |bar| {
                bar.tracking.set(false);
                if bar.hover.replace(None).is_some() {
                    paint(bar);
                }
            });
            hover_changed(hwnd, None);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_PREVIEW => {
            let _ = unsafe { KillTimer(Some(hwnd), TIMER_PREVIEW) };
            let hovered = with_bar(hwnd, |bar| bar.hover.get()).flatten();
            if let Some(Item::App(i)) = hovered
                && slot(i).is_some_and(|s| s.running())
                && crate::picker::showing().is_none()
            {
                open_picker(hwnd, i, crate::picker::Mode::Preview);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            if let Some(Item::Tray(i)) = item_at(hwnd, x_of(lparam)) {
                press_tray(i, Press::Double);
                SKIP_UP.set(true);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            // The bar never takes the focus, so a click on it does not close the
            // picker by itself. A preview just goes.
            let _ = unsafe { KillTimer(Some(hwnd), TIMER_PREVIEW) };
            let picking = crate::picker::close()
                .filter(|(_, mode)| *mode == crate::picker::Mode::Pick)
                .map(|(app, _)| app);
            if SKIP_UP.replace(false) {
                return LRESULT(0);
            }
            let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            match item_at(hwnd, x_of(lparam)) {
                Some(Item::Tray(i)) => press_tray(i, Press::Left),
                Some(Item::Start) => {
                    if CONFIG.with_borrow(|c| c.bar.start_button) == StartButton::Launcher {
                        crate::launcher::toggle();
                    } else {
                        launch::open_start();
                    }
                }
                Some(Item::Clock) => launch::open_notifications(),
                Some(Item::App(i)) if shift => open_new(i),
                Some(Item::App(i)) => click_app(hwnd, i, picking),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            crate::picker::close();
            match item_at(hwnd, x_of(lparam)) {
                Some(Item::App(i)) => open_new(i),
                Some(Item::Tray(i)) => press_tray(i, Press::Middle),
                _ => {}
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            crate::picker::close();
            match item_at(hwnd, x_of(lparam)) {
                Some(Item::App(i)) => app_menu(hwnd, i),
                Some(Item::Tray(i)) => press_tray(i, Press::Right),
                _ => match bar_menu(hwnd) {
                    MENU_QUIT => post_control(WM_CLOSE),
                    MENU_SETTINGS => {
                        let path = CONFIG_PATH.with_borrow(Clone::clone);
                        if let Err(e) = menyou_launcher::open_settings(&path) {
                            log::warn!("could not open the settings: {e}");
                        }
                    }
                    _ => {}
                },
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn post_control(msg: u32) {
    let control = CONTROL.get();
    if !control.is_invalid() {
        let _ = unsafe { PostMessageW(Some(control), msg, WPARAM(0), LPARAM(0)) };
    }
}

fn slot(i: usize) -> Option<menyou_core::apps::Slot> {
    APPS.with_borrow(|apps| apps.as_ref().and_then(|a| a.slots.get(i).cloned()))
}

/// A left click on app `i` of the bar `hwnd`. `picking` is the app the window
/// picker was open for: clicking its button again only closes the picker.
fn click_app(hwnd: HWND, i: usize, picking: Option<String>) {
    let Some(slot) = slot(i) else { return };
    if picking.is_some_and(|app| same_app(&app, &slot.app)) {
        return;
    }
    let foreground = APPS.with_borrow(|a| a.as_ref().and_then(Apps::foreground));
    match menyou_core::apps::click(&slot, foreground) {
        Click::Launch => launch::launch(slot.pin.as_deref().unwrap_or(&slot.app)),
        Click::Activate(window) => shell_apps::activate(window),
        Click::Minimize(window) => shell_apps::minimize(window),
        Click::Pick => open_picker(hwnd, i, crate::picker::Mode::Pick),
    }
}

/// Opens the window picker over app `i`'s button on the bar `hwnd`.
fn open_picker(hwnd: HWND, i: usize, mode: crate::picker::Mode) {
    let Some(slot) = slot(i) else { return };
    let front = APPS.with_borrow(|a| a.as_ref().and_then(Apps::foreground));
    let Some((anchor, icon)) = with_bar(hwnd, |bar| {
        let placed = bar
            .placed
            .borrow()
            .iter()
            .find(|p| p.item == Item::App(i))
            .copied()?;
        let mut rect = windows::Win32::Foundation::RECT::default();
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        let button = windows::Win32::Foundation::RECT {
            left: rect.left + placed.x,
            right: rect.left + placed.x + placed.width,
            ..rect
        };
        let anchor = crate::picker::Anchor {
            button,
            above: edge() == Edge::Bottom,
            monitor: bar.monitor.rect,
            dpi: bar.monitor.dpi,
        };
        let icon = crate::apps::icon_key(&slot.app, scene::icon_side(bar.size.get().1));
        Some((anchor, icon))
    })
    .flatten() else {
        return;
    };
    crate::picker::open(mode, &slot.app, &icon, &slot.windows, front, anchor);
}

/// The pointer moved to `item` on the bar `hwnd`: show that app's previews after
/// a moment, or at once when another app's are already showing (T25).
fn hover_changed(hwnd: HWND, item: Option<Item>) {
    use crate::picker::Mode;
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_PREVIEW);
    }
    let running = match item {
        Some(Item::App(i)) => slot(i).is_some_and(|s| s.running()).then_some(i),
        _ => None,
    };
    let showing = crate::picker::showing();
    match (running, showing) {
        // The picker has the keyboard; leave it.
        (_, Some((_, Mode::Pick))) => {}
        (Some(i), Some((app, Mode::Preview))) => {
            if slot(i).is_some_and(|s| !same_app(&s.app, &app)) {
                open_picker(hwnd, i, Mode::Preview);
            }
        }
        (Some(_), None) => unsafe {
            SetTimer(Some(hwnd), TIMER_PREVIEW, PREVIEW_MS, None);
        },
        (None, _) => crate::picker::leave_soon(),
    }
}

/// Starts another window of an app, as middle click and Shift+click do.
fn open_new(i: usize) {
    if let Some(slot) = slot(i) {
        launch::launch(slot.pin.as_deref().unwrap_or(&slot.app));
    }
}

/// The right-click menu of an app.
fn app_menu(hwnd: HWND, i: usize) {
    let Some(slot) = slot(i) else { return };
    let name = APPS.with_borrow(|a| a.as_ref().map(|a| a.name(&slot)).unwrap_or_default());
    let name = HSTRING::from(name);
    let chosen = show_menu(hwnd, |menu| unsafe {
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &name);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let open = if slot.running() {
            w!("New window")
        } else {
            w!("Open")
        };
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, open);
        if slot.pin.is_some() {
            let _ = AppendMenuW(menu, MF_STRING, MENU_UNPIN, w!("Unpin from bar"));
        } else {
            let _ = AppendMenuW(menu, MF_STRING, MENU_PIN, w!("Pin to bar"));
        }
        if slot.running() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let close = if slot.windows.len() > 1 {
                w!("Close all windows")
            } else {
                w!("Close window")
            };
            let _ = AppendMenuW(menu, MF_STRING, MENU_CLOSE, close);
        }
    });
    match chosen {
        MENU_OPEN => open_new(i),
        MENU_PIN => {
            let mut pinned = APPS.with_borrow(|a| a.as_ref().map(Apps::pinned).unwrap_or_default());
            pinned.push(slot.app.clone());
            save_pinned(pinned);
        }
        MENU_UNPIN => {
            let mut pinned = APPS.with_borrow(|a| a.as_ref().map(Apps::pinned).unwrap_or_default());
            if let Some(entry) = &slot.pin {
                pinned.retain(|p| !same_app(p, entry));
            }
            save_pinned(pinned);
        }
        MENU_CLOSE => slot.windows.iter().for_each(|&w| shell_apps::close(w)),
        _ => {}
    }
}

/// Writes the pinned list to the config file and shows it at once; the file
/// watcher then sees the same list and changes nothing more.
fn save_pinned(pinned: Vec<String>) {
    let path = CONFIG_PATH.with_borrow(Clone::clone);
    if let Err(e) = crate::config_file::save_pinned(&path, &pinned) {
        log::error!("could not save the pinned apps to {}: {e}", path.display());
        return;
    }
    let mut new = CONFIG.with_borrow(Clone::clone);
    new.pinned = pinned;
    apply_config(new);
}

/// The bar's right-click menu. Returns the chosen item, or 0.
fn bar_menu(hwnd: HWND) -> usize {
    show_menu(hwnd, |menu| unsafe {
        let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("Settings"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit MenYou"));
    })
}

/// Shows a popup menu at the pointer. Returns the chosen item, or 0.
fn show_menu(hwnd: HWND, fill: impl FnOnce(HMENU)) -> usize {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        fill(menu);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without this the menu doesn't close when you click elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            at.x,
            at.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    }
}

/// Registers the launcher's shortcut and the `shortcuts` with Windows, replacing
/// the ones registered before. A shortcut another app holds is logged, and the
/// launcher shows it when opened from the start button.
fn register_hotkeys() {
    let control = CONTROL.get();
    unsafe {
        let _ = UnregisterHotKey(Some(control), HOTKEY_LAUNCHER);
        for i in 0..SHORTCUTS.get() {
            let _ = UnregisterHotKey(Some(control), HOTKEY_SHORTCUTS + i);
        }
    }
    let (launcher, shortcuts) = CONFIG.with_borrow(|c| (c.launcher_hotkey(), c.shortcuts.clone()));
    let register = |id: i32, key: Hotkey| unsafe {
        RegisterHotKey(
            Some(control),
            id,
            HOT_KEY_MODIFIERS(key.modifiers) | MOD_NOREPEAT,
            key.key,
        )
    };
    let problem = match register(HOTKEY_LAUNCHER, launcher) {
        Ok(()) => {
            log::info!("launcher shortcut: {launcher}");
            None
        }
        Err(e) => {
            log::warn!("the launcher shortcut {launcher} is taken by another app: {e}");
            Some(format!(
                "{launcher} is taken by another app. Pick another in launcher.hotkey."
            ))
        }
    };
    crate::launcher::set_hotkey_problem(problem);
    for (i, shortcut) in shortcuts.iter().enumerate() {
        let Ok(keys) = Hotkey::parse(&shortcut.keys) else {
            continue;
        };
        if let Err(e) = register(HOTKEY_SHORTCUTS + i as i32, keys) {
            log::warn!(
                "the shortcut {keys} for {} is taken by another app: {e}",
                shortcut.run
            );
        }
    }
    SHORTCUTS.set(shortcuts.len() as i32);
}

/// Ctrl+C or closing the console (debug builds): quit cleanly so the taskbar comes back.
unsafe extern "system" fn on_console_close(_: u32) -> BOOL {
    if let Ok(hwnd) = unsafe { FindWindowW(CONTROL_CLASS, None) } {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    true.into()
}

/// Hooks Explorer's tray (again, after Explorer restarts). Without the hook library
/// the bar simply shows no tray.
fn start_tray() {
    TRAY_HOOK.take();
    TRAY.set(Area::default());
    if TRAY_HOST.get().is_invalid() {
        return;
    }
    match tray::Hook::install() {
        Ok(hook) => {
            log::info!("tray hooked");
            TRAY_HOOK.set(Some(hook));
        }
        Err(e) => log::warn!("no tray icons: {e}"),
    }
}

/// The tray icons to show: not hidden by their app, with a picture, and whose app
/// still runs.
fn tray_visible() -> Vec<Icon> {
    TRAY.with_borrow(|area| {
        area.icons
            .iter()
            .filter(|i| !i.hidden && i.image && tray::alive(i))
            .cloned()
            .collect()
    })
}

fn press_tray(i: usize, press: Press) {
    if let Some(icon) = tray_visible().get(i) {
        tray::press(icon, press);
    }
}

/// Receives the hook's copies of the apps' tray messages.
unsafe extern "system" fn tray_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_COPYDATA {
        // SAFETY: this is the lParam of the WM_COPYDATA being handled.
        let Some(data) = (unsafe { tray::copied(lparam) }) else {
            return LRESULT(0);
        };
        let Some(update) = parse(data) else {
            return LRESULT(1);
        };
        // The icon handle is only valid now, so its picture is read now.
        let side = TRAY_SIDE.get();
        let key = TRAY.with_borrow(|area| {
            let probe = Icon {
                key: update.guid.map_or(
                    menyou_core::tray::Key::Window(update.window, update.id),
                    menyou_core::tray::Key::Guid,
                ),
                window: update.window,
                id: update.id,
                callback: 0,
                version: 0,
                tip: String::new(),
                hidden: false,
                image: false,
                app: String::new(),
            };
            // An app that restarted keeps its GUID; the key follows the GUID.
            area.icons
                .iter()
                .find(|i| {
                    i.key == probe.key
                        || (update.guid.is_none() && i.window == update.window && i.id == update.id)
                })
                .map_or(probe.key, |i| i.key)
                .text()
        });
        let image = update
            .icon
            .and_then(|icon| tray::picture(icon, side))
            .is_some_and(|pixels| {
                RENDERER.with_borrow(|r| {
                    r.as_ref()
                        .and_then(Renderer::painter)
                        .is_some_and(|p| p.add_bitmap(&key, &pixels).is_ok())
                })
            });
        let changed = TRAY.with_borrow_mut(|area| area.apply(&update, image));
        if changed && !TRAY_PENDING.replace(true) {
            let set = unsafe {
                SetCoalescableTimer(Some(CONTROL.get()), TIMER_TRAY, TRAY_SETTLE_MS, None, 0)
            };
            if set == 0 {
                TRAY_PENDING.set(false);
                after_apps_changed();
            }
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
