//! The apps on the bar: the open windows in the order they were first seen, the
//! pinned apps, and their icons and names, which a worker thread loads (T10, T11).

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use menyou_core::apps::{self, Pin, Pixels, Slot, Window};
use menyou_shell::apps::{self as shell_apps, Found};
use menyou_shell::{icons, launch};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// An icon (and name) to load.
struct Job {
    key: String,
    /// The slot's app id, which names are kept by.
    id: String,
    /// What to ask the shell about: the pinned entry or the app id.
    app: String,
    path: String,
    window: isize,
    side: u32,
}

/// What the worker found.
pub struct Loaded {
    pub key: String,
    pub app: String,
    pub pixels: Option<Pixels>,
    pub name: Option<String>,
}

pub struct Apps {
    /// Open app windows, oldest first.
    windows: Vec<Found>,
    pins: Vec<Pin>,
    foreground: isize,
    flashing: HashSet<isize>,
    pub slots: Vec<Slot>,
    /// Display names by app id (lowercase).
    names: HashMap<String, String>,
    /// Icon keys asked for, loaded or not, so each is asked for once.
    asked: HashSet<String>,
    jobs: Sender<Job>,
    done: Arc<Mutex<Vec<Loaded>>>,
}

/// The key of an app's icon at one size.
pub fn icon_key(app: &str, side: u32) -> String {
    format!("{side}:{}", app.to_lowercase())
}

impl Apps {
    /// Starts the icon worker, which posts `message` to `notify` when icons are ready.
    pub fn new(notify: HWND, message: u32) -> Self {
        let (jobs, rx) = mpsc::channel();
        let done = Arc::new(Mutex::new(Vec::new()));
        let raw = notify.0 as isize;
        let out = done.clone();
        let spawned = std::thread::Builder::new()
            .name("icons".into())
            .stack_size(256 * 1024)
            .spawn(move || work(&rx, &out, raw, message));
        if let Err(e) = spawned {
            log::error!("could not start the icon thread: {e}");
        }
        Self {
            windows: Vec::new(),
            pins: Vec::new(),
            foreground: 0,
            flashing: HashSet::new(),
            slots: Vec::new(),
            names: HashMap::new(),
            asked: HashSet::new(),
            jobs,
            done,
        }
    }

    /// Takes the pinned list from the config; shortcuts match the program they open.
    pub fn set_pins(&mut self, entries: &[String]) {
        self.pins = entries
            .iter()
            .map(|entry| Pin {
                entry: entry.clone(),
                app: launch::shortcut_target(entry).unwrap_or_else(|| entry.clone()),
            })
            .collect();
        self.regroup();
    }

    /// Takes a fresh window list from [`shell_apps::list`]. Returns whether the slots changed.
    ///
    /// The list is made by the caller, not here: making it calls into Explorer over COM,
    /// and while that call waits this thread handles messages sent to it (tray updates,
    /// for one). Those handlers borrow the apps, so the list must be made while the
    /// apps are not borrowed.
    pub fn refresh(&mut self, found: Vec<Found>) -> bool {
        // Known windows keep their places; new ones go last, the ones further back
        // first (the list comes front to back).
        self.windows
            .retain(|w| found.iter().any(|f| f.handle == w.handle));
        for f in found.iter().rev() {
            match self.windows.iter_mut().find(|w| w.handle == f.handle) {
                // An app can set its id after its window appears.
                Some(known) => *known = f.clone(),
                None => self.windows.push(f.clone()),
            }
        }
        self.flashing
            .retain(|h| found.iter().any(|f| f.handle == *h));
        self.foreground = shell_apps::foreground();
        self.regroup()
    }

    /// A window was brought to the front: it stops flashing.
    pub fn activated(&mut self, handle: isize) -> bool {
        self.flashing.remove(&handle);
        self.foreground = handle;
        self.regroup()
    }

    /// A window asks for attention.
    pub fn flash(&mut self, handle: isize) -> bool {
        if handle == shell_apps::foreground() {
            return false;
        }
        self.flashing.insert(handle);
        self.regroup()
    }

    fn regroup(&mut self) -> bool {
        let windows: Vec<Window> = self
            .windows
            .iter()
            .map(|f| Window {
                handle: f.handle,
                app: f.app.clone(),
            })
            .collect();
        let foreground = (self.foreground != 0).then_some(self.foreground);
        let slots = apps::slots(&self.pins, &windows, foreground, &self.flashing);
        let changed = slots != self.slots;
        self.slots = slots;
        changed
    }

    pub fn foreground(&self) -> Option<isize> {
        let front = shell_apps::foreground();
        (front != 0).then_some(front)
    }

    /// Asks the worker for the icons of every slot at `side` pixels that are not
    /// asked for yet.
    pub fn want_icons(&mut self, side: u32) {
        for slot in &self.slots {
            let key = icon_key(&slot.app, side);
            if !self.asked.insert(key.clone()) {
                continue;
            }
            let path = slot
                .windows
                .first()
                .and_then(|h| self.windows.iter().find(|w| w.handle == *h))
                .map(|w| w.path.clone())
                .unwrap_or_default();
            let _ = self.jobs.send(Job {
                key,
                id: slot.app.clone(),
                app: slot.pin.clone().unwrap_or_else(|| slot.app.clone()),
                path,
                window: slot.windows.first().copied().unwrap_or(0),
                side,
            });
        }
    }

    /// Whether `key` is still needed by a slot, so its bitmap can be kept.
    pub fn needs(&self, key: &str) -> bool {
        self.slots.iter().any(|s| {
            key.split_once(':')
                .is_some_and(|(_, app)| app == s.app.to_lowercase())
        })
    }

    /// Forgets icons no slot needs, so they load again if the app comes back.
    pub fn forget_unused(&mut self) {
        let slots = &self.slots;
        self.asked.retain(|key| {
            key.split_once(':')
                .is_some_and(|(_, app)| slots.iter().any(|s| s.app.to_lowercase() == app))
        });
    }

    /// What the worker finished since the last call.
    pub fn take_loaded(&mut self) -> Vec<Loaded> {
        let loaded = self
            .done
            .lock()
            .map(|mut d| std::mem::take(&mut *d))
            .unwrap_or_default();
        for l in &loaded {
            if let Some(name) = &l.name {
                self.names.insert(l.app.to_lowercase(), name.clone());
            }
        }
        loaded
    }

    /// The name to show for a slot.
    pub fn name(&self, slot: &Slot) -> String {
        self.names
            .get(&slot.app.to_lowercase())
            .cloned()
            .or_else(|| slot.windows.first().map(|&h| shell_apps::title(h)))
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| {
                slot.app
                    .rsplit(['\\', '/', '!'])
                    .next()
                    .unwrap_or(&slot.app)
                    .to_owned()
            })
    }

    /// The pinned entries, as the config has them.
    pub fn pinned(&self) -> Vec<String> {
        self.pins.iter().map(|p| p.entry.clone()).collect()
    }
}

/// The icon worker: loads one icon at a time, posting `message` to `notify` after each.
fn work(jobs: &Receiver<Job>, done: &Mutex<Vec<Loaded>>, notify: isize, message: u32) {
    // SAFETY: COM for the shell's icons on this thread, left when it ends.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    while let Ok(job) = jobs.recv() {
        let mut pixels = icons::of_app(&job.app, job.side);
        if pixels.is_err() && !job.path.is_empty() {
            pixels = icons::of_app(&job.path, job.side);
        }
        if pixels.is_err() && job.window != 0 {
            pixels = icons::of_window(job.window, job.side);
        }
        if let Err(e) = &pixels {
            log::debug!("no icon for {}: {e}", job.app);
        }
        let name = icons::name_of(&job.app);
        if let Ok(mut d) = done.lock() {
            d.push(Loaded {
                key: job.key,
                app: job.id,
                pixels: pixels.ok(),
                name,
            });
        }
        let window = HWND(notify as *mut std::ffi::c_void);
        // SAFETY: posting to the control window; fails harmlessly once it is gone.
        let _ = unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) };
    }
    if com {
        // SAFETY: pairs with the CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
}
