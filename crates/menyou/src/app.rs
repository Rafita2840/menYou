//! The running app: one hidden control window, one bar window per monitor, and the
//! message loop (T02, T03).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

use menyou_core::config::{self, Config};
use menyou_render::{Renderer, Surface, Tint, transparency_enabled};
use menyou_shell::appbar::{self, Edge};
use menyou_shell::monitors::{self, Monitor};
use menyou_shell::taskbar;
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, HBRUSH};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, HWND_TOPMOST, IDC_ARROW, LoadCursorW,
    MA_NOACTIVATE, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNA, SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos,
    ShowWindow, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    WM_APP, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_MOUSEACTIVATE,
    WM_RBUTTONUP, WM_SETTINGCHANGE, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, w};

const CONTROL_CLASS: PCWSTR = w!("MenYou.Control");
const BAR_CLASS: PCWSTR = w!("MenYou.Bar");
/// The shell's app bar notifications, sent to each bar.
const WM_APPBAR: u32 = WM_APP + 1;
/// Rebuild every bar (monitors or scaling changed). Posted, so a bar never destroys itself
/// inside its own window procedure.
const WM_REBUILD: u32 = WM_APP + 2;
/// A new config arrived from the watcher thread (in `PENDING_CONFIG`).
const WM_CONFIG: u32 = WM_APP + 3;
const MENU_QUIT: usize = 1;
/// The bar's background when Composition is unavailable (GDI, `0x00BBGGRR`).
const BAR_COLOR: u32 = 0x001C_1C1C;
/// Windows 11's dark taskbar grey over the glass.
const TINT: Tint = Tint {
    rgb: 0x1C1C1C,
    opacity: 0.72,
};

struct Bar {
    hwnd: HWND,
    monitor: Monitor,
    /// The glass; `None` when Composition is unavailable and GDI paints the colour.
    surface: Option<Surface>,
}

/// The control window for other threads (an `HWND` isn't `Send`).
static CONTROL_RAW: AtomicIsize = AtomicIsize::new(0);
/// The latest config from the watcher, picked up on `WM_CONFIG`.
static PENDING_CONFIG: Mutex<Option<Config>> = Mutex::new(None);

thread_local! {
    static CONFIG: RefCell<Config> = RefCell::new(Config::default());
    static CONTROL: Cell<HWND> = Cell::new(HWND::default());
    static BARS: RefCell<Vec<Bar>> = const { RefCell::new(Vec::new()) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) };
    /// Whether Windows' transparency effects are on, so the bars show glass.
    static GLASS: Cell<bool> = const { Cell::new(true) };
}

/// Starts MenYou and runs until it quits. Returns the process exit code.
pub fn run(config_path: PathBuf) -> i32 {
    log::info!("MenYou {} starting", env!("CARGO_PKG_VERSION"));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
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
    log::info!("config: {}", config_path.display());
    CONFIG.set(crate::config_file::load_or_create(&config_path));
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

    taskbar::hide();
    build_bars(instance);

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // WM_CLOSE already restored; this covers a quit message from anywhere else.
    destroy_bars();
    if taskbar::left_hidden() {
        taskbar::restore();
    }
    log::info!("MenYou stopped");
    0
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
    let bar = WNDCLASSW {
        lpfnWndProc: Some(bar_proc),
        hInstance: instance,
        lpszClassName: BAR_CLASS,
        hCursor: cursor,
        hbrBackground: HBRUSH(
            unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(BAR_COLOR)) }.0,
        ),
        ..Default::default()
    };
    unsafe {
        if RegisterClassW(&control) == 0 || RegisterClassW(&bar) == 0 {
            return Err(windows::core::Error::from_thread());
        }
    }
    Ok(())
}

/// A hidden top-level window (not message-only, so it gets broadcasts such as
/// `TaskbarCreated`, display changes and the end of the session).
fn create_control(instance: HINSTANCE) -> windows::core::Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CONTROL_CLASS,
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
                .map(|r| r.attach(hwnd, TINT, GLASS.get()))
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
        };
        place(&bar);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNA);
        }
        bars.push(bar);
    }
    log::info!("{} bar(s) on {:?} edge", bars.len(), edge());
    BARS.set(bars);
}

fn place(bar: &Bar) {
    let height = CONFIG.with_borrow(|c| c.bar.height);
    let rc = appbar::place(
        bar.hwnd,
        bar.monitor.rect,
        edge(),
        bar.monitor.scale(height),
    );
    unsafe {
        let _ = SetWindowPos(
            bar.hwnd,
            Some(HWND_TOPMOST),
            rc.left,
            rc.top,
            rc.right - rc.left,
            rc.bottom - rc.top,
            SWP_NOACTIVATE,
        );
    }
}

fn destroy_bars() {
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

fn rebuild() {
    destroy_bars();
    if let Ok(module) = unsafe { GetModuleHandleW(None) } {
        build_bars(module.into());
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
            // Explorer restarted: its new taskbar is visible and our app bars are gone.
            log::info!("Explorer restarted");
            taskbar::hide();
            rebuild();
            LRESULT(0)
        }
        WM_CONFIG => {
            let new = PENDING_CONFIG.lock().ok().and_then(|mut slot| slot.take());
            if let Some(new) = new
                && CONFIG.with_borrow(|old| *old != new)
            {
                log::info!("config changed");
                CONFIG.set(new);
                rebuild();
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            // Cheap to read; covers "Transparency effects" being switched.
            let glass = transparency_enabled();
            if glass != GLASS.get() {
                log::info!("transparency effects {}", if glass { "on" } else { "off" });
                GLASS.set(glass);
                BARS.with_borrow(|bars| {
                    for surface in bars.iter().filter_map(|b| b.surface.as_ref()) {
                        if let Err(e) = surface.set(TINT, glass) {
                            log::warn!("could not switch the glass: {e}");
                        }
                    }
                });
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DISPLAYCHANGE | WM_REBUILD => {
            rebuild();
            LRESULT(0)
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                log::info!("session ending");
                destroy_bars();
                taskbar::restore();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            log::info!("quitting");
            CONTROL_RAW.store(0, Ordering::Release);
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

unsafe extern "system" fn bar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APPBAR => {
            if wparam.0 == appbar::ABN_POSCHANGED {
                BARS.with_borrow(|bars| {
                    if let Some(bar) = bars.iter().find(|b| b.hwnd == hwnd) {
                        place(bar);
                    }
                });
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            post_control(WM_REBUILD);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_RBUTTONUP => {
            if show_menu(hwnd) == MENU_QUIT {
                post_control(WM_CLOSE);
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

/// The bar's right-click menu. Returns the chosen item, or 0.
fn show_menu(hwnd: HWND) -> usize {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit MenYou"));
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
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    }
}

/// Ctrl+C or closing the console (debug builds): quit cleanly so the taskbar comes back.
unsafe extern "system" fn on_console_close(_: u32) -> BOOL {
    if let Ok(hwnd) = unsafe { FindWindowW(CONTROL_CLASS, None) } {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    true.into()
}
