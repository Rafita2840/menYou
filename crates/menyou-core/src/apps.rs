//! The apps on the bar: which windows count, how they group into slots with the
//! pinned apps, and what a click on a slot does (T10, T11).
//!
//! The window rules are nutch's (`nutch_core::apps`, MIT), so both apps list the
//! same windows.

use std::collections::HashSet;

/// What a window looks like to the filter. Gathered by `menyou-shell`; deciding
/// is kept here so it can be tested.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// A top-level window (its own root).
    pub top_level: bool,
    pub visible: bool,
    pub title: String,
    pub has_owner: bool,
    pub app_window: bool,
    pub tool_window: bool,
    pub no_activate: bool,
    /// The shell's `ITaskList_Deleted` property is set.
    pub deleted: bool,
    pub cloaked: bool,
    /// On no virtual desktop: a packaged app Windows preloaded and keeps hidden.
    pub on_no_desktop: bool,
    /// A packaged app's frame (`ApplicationFrameWindow`) with no app inside it
    /// (no `Windows.UI.Core.CoreWindow` child), as when Windows preloads or
    /// suspends the app out of sight.
    pub empty_frame: bool,
    pub class: String,
    /// The executable's file name, such as `explorer.exe`.
    pub process: String,
}

/// Explorer's own surfaces: Start, search and the like.
const SHELL_CLASSES: [&str; 5] = [
    "ImmersiveBackgroundWindow",
    "SearchPane",
    "NativeHWNDHost",
    "Shell_CharmWindow",
    "ImmersiveLauncher",
];

/// Whether a window is one the taskbar would show: top-level, titled and visible;
/// no owner unless it asks to be an app window; not a tool window or one that
/// never takes the focus; not removed from the taskbar. Cloaked windows stay
/// (window managers cloak other workspaces' windows), except packaged apps on no
/// virtual desktop, which Windows preloads and keeps hidden, cloaked frames with
/// no app inside (Settings waiting in the background), and cloaked bare core
/// windows (the Windows Input Experience).
pub fn is_app(facts: &Facts) -> bool {
    let explorer = facts.process.eq_ignore_ascii_case("explorer.exe");
    let shell = explorer && SHELL_CLASSES.contains(&facts.class.as_str());
    let ghost = facts.cloaked
        && facts.on_no_desktop
        && facts
            .process
            .eq_ignore_ascii_case("ApplicationFrameHost.exe");
    let hidden_frame = facts.cloaked && facts.empty_frame;
    // Packaged apps show through their frame; a core window on its own is system UI.
    let bare_core = facts.cloaked && facts.class == "Windows.UI.Core.CoreWindow";
    facts.top_level
        && facts.visible
        && !facts.title.trim().is_empty()
        && (!facts.has_owner || facts.app_window)
        && (!facts.no_activate || facts.app_window)
        && !facts.tool_window
        && !facts.deleted
        && !shell
        && !ghost
        && !hidden_frame
        && !bare_core
}

/// Whether an app id is a file path (`C:\…`, `\\server\…`, `%VAR%\…`) rather than
/// an AppUserModelID. AppUserModelIDs can hold backslashes too
/// (`{GUID}\Folder\app.exe`), so only the start counts.
pub fn is_path(id: &str) -> bool {
    let b = id.as_bytes();
    id.starts_with("\\\\")
        || id.starts_with('%')
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/'))
}

/// Whether two app ids name the same app. Windows paths and AppUserModelIDs are
/// both case-insensitive.
pub fn same_app(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

/// An open app window, as the shell found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    /// AppUserModelID if the window has one, else the executable's path.
    pub app: String,
}

/// A pinned entry: what the config says, and the id running windows of it have
/// (the target of a shortcut, for example).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    /// As written in the config; launched as is.
    pub entry: String,
    /// What a running window of this app reports as its app id.
    pub app: String,
}

impl Pin {
    /// A pin whose running windows report the entry itself.
    pub fn plain(entry: &str) -> Self {
        Self {
            entry: entry.to_owned(),
            app: entry.to_owned(),
        }
    }
}

/// One button on the bar: a pinned app, a running app, or both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The app id windows report, or the pinned entry's when nothing runs.
    pub app: String,
    /// The config entry, when pinned.
    pub pin: Option<String>,
    /// Open windows of this app, in the order they were first seen.
    pub windows: Vec<isize>,
    /// One of its windows is in front.
    pub active: bool,
    /// One of its windows asks for attention.
    pub flashing: bool,
}

impl Slot {
    pub fn running(&self) -> bool {
        !self.windows.is_empty()
    }
}

/// The slots in bar order: pinned apps in config order, then the other running
/// apps in the order their first window was seen. `windows` must already be in
/// first-seen order.
pub fn slots(
    pins: &[Pin],
    windows: &[Window],
    foreground: Option<isize>,
    flashing: &HashSet<isize>,
) -> Vec<Slot> {
    let mut slots: Vec<Slot> = Vec::with_capacity(pins.len() + windows.len());
    for pin in pins {
        // A duplicate pin would be an empty button that never lights up.
        if slots.iter().any(|s| same_app(&s.app, &pin.app)) {
            continue;
        }
        slots.push(Slot {
            app: pin.app.clone(),
            pin: Some(pin.entry.clone()),
            windows: Vec::new(),
            active: false,
            flashing: false,
        });
    }
    for window in windows {
        let slot = match slots.iter().position(|s| same_app(&s.app, &window.app)) {
            Some(i) => &mut slots[i],
            None => {
                slots.push(Slot {
                    app: window.app.clone(),
                    pin: None,
                    windows: Vec::new(),
                    active: false,
                    flashing: false,
                });
                slots.last_mut().expect("just pushed")
            }
        };
        slot.windows.push(window.handle);
        slot.active |= foreground == Some(window.handle);
        slot.flashing |= flashing.contains(&window.handle);
    }
    slots
}

/// What a left click on a slot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Nothing is open: start the app.
    Launch,
    /// Bring this window to the front (restoring it if minimized).
    Activate(isize),
    /// The only window is already in front: minimize it.
    Minimize(isize),
    /// Several windows: let the user pick one (T24).
    Pick,
}

/// A left click: start the app if nothing is open; with one window, bring it to
/// the front or minimize it if it already is; with several, open the window picker.
pub fn click(slot: &Slot, foreground: Option<isize>) -> Click {
    match slot.windows.as_slice() {
        [] => Click::Launch,
        [only] if foreground == Some(*only) => Click::Minimize(*only),
        [only] => Click::Activate(*only),
        _ => Click::Pick,
    }
}

/// A small BGRA picture, top row first, such as an app's icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Makes icon pixels premultiplied if they are not. The shell hands some icons
/// over with plain alpha; drawn as premultiplied, their transparent pixels (often
/// white) show as a pale square. Premultiplied pixels never have a colour above
/// their alpha, so those are left as they are.
pub fn premultiply(data: &mut [u8]) {
    let plain = data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[0] > p[3] || p[1] > p[3] || p[2] > p[3]);
    if plain {
        for pixel in data.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_window() -> Facts {
        Facts {
            top_level: true,
            visible: true,
            title: "Document - Editor".into(),
            class: "EditorWindow".into(),
            process: "editor.exe".into(),
            ..Default::default()
        }
    }

    #[test]
    fn plain_window_is_an_app() {
        assert!(is_app(&app_window()));
    }

    #[test]
    fn untitled_owned_tool_and_hidden_windows_are_not() {
        for change in [
            (|f: &mut Facts| f.title = "  ".into()) as fn(&mut Facts),
            |f| f.has_owner = true,
            |f| f.tool_window = true,
            |f| f.visible = false,
            |f| f.top_level = false,
            |f| f.no_activate = true,
            |f| f.deleted = true,
        ] {
            let mut facts = app_window();
            change(&mut facts);
            assert!(!is_app(&facts), "{facts:?}");
        }
    }

    #[test]
    fn app_window_style_overrides_owner_and_no_activate() {
        let mut facts = app_window();
        facts.has_owner = true;
        facts.no_activate = true;
        facts.app_window = true;
        assert!(is_app(&facts));
    }

    #[test]
    fn explorer_shell_surfaces_are_not_apps_but_folders_are() {
        let mut facts = app_window();
        facts.process = "Explorer.EXE".into();
        facts.class = "ImmersiveLauncher".into();
        assert!(!is_app(&facts));
        facts.class = "CabinetWClass".into();
        assert!(is_app(&facts));
    }

    #[test]
    fn preloaded_packaged_apps_are_hidden_but_cloaked_windows_stay() {
        let mut facts = app_window();
        facts.cloaked = true;
        assert!(is_app(&facts));
        facts.process = "ApplicationFrameHost.exe".into();
        facts.on_no_desktop = true;
        assert!(!is_app(&facts));
    }

    #[test]
    fn hidden_packaged_frames_and_core_windows_are_not_apps() {
        // Settings waiting in the background: a cloaked frame with no app in it.
        let mut frame = app_window();
        frame.process = "ApplicationFrameHost.exe".into();
        frame.class = "ApplicationFrameWindow".into();
        frame.cloaked = true;
        frame.empty_frame = true;
        assert!(!is_app(&frame));
        // The same app open on screen, or minimized (not cloaked), stays.
        frame.empty_frame = false;
        assert!(is_app(&frame));
        frame.empty_frame = true;
        frame.cloaked = false;
        assert!(is_app(&frame));
        // The Windows Input Experience.
        let mut input = app_window();
        input.process = "TextInputHost.exe".into();
        input.class = "Windows.UI.Core.CoreWindow".into();
        input.cloaked = true;
        assert!(!is_app(&input));
    }

    #[test]
    fn paths_and_app_ids() {
        assert!(is_path(r"C:\Program Files\App\app.exe"));
        assert!(is_path("d:/tools/x.exe"));
        assert!(is_path(r"\\server\share\x.exe"));
        assert!(is_path(r"%LOCALAPPDATA%\x\x.exe"));
        assert!(!is_path("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"));
        assert!(!is_path(
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\App\app.exe"
        ));
        assert!(!is_path("Chrome"));
    }

    fn w(handle: isize, app: &str) -> Window {
        Window {
            handle,
            app: app.into(),
        }
    }

    #[test]
    fn pinned_first_then_running_grouped_by_app() {
        let pins = [Pin::plain("B"), Pin::plain("A")];
        let windows = [w(1, "C"), w(2, "a"), w(3, "C"), w(4, "D")];
        let slots = slots(&pins, &windows, Some(3), &HashSet::from([4]));
        let apps: Vec<_> = slots.iter().map(|s| s.app.as_str()).collect();
        assert_eq!(apps, ["B", "A", "C", "D"]);
        assert!(!slots[0].running());
        assert_eq!(slots[1].windows, [2]);
        assert_eq!(slots[1].pin.as_deref(), Some("A"));
        assert_eq!(slots[2].windows, [1, 3]);
        assert!(slots[2].active);
        assert!(!slots[1].active);
        assert!(slots[3].flashing);
        assert_eq!(slots[3].pin, None);
    }

    #[test]
    fn shortcut_pins_match_their_target() {
        let pins = [Pin {
            entry: r"C:\Users\me\Desktop\Editor.lnk".into(),
            app: r"C:\Apps\editor.exe".into(),
        }];
        let slots = slots(&pins, &[w(7, r"c:\apps\EDITOR.exe")], None, &HashSet::new());
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].windows, [7]);
        assert_eq!(
            slots[0].pin.as_deref(),
            Some(r"C:\Users\me\Desktop\Editor.lnk")
        );
    }

    #[test]
    fn duplicate_pins_make_one_slot() {
        let slots = slots(
            &[Pin::plain("A"), Pin::plain("a")],
            &[],
            None,
            &HashSet::new(),
        );
        assert_eq!(slots.len(), 1);
    }

    fn slot(windows: &[isize]) -> Slot {
        Slot {
            app: "A".into(),
            pin: None,
            windows: windows.to_vec(),
            active: false,
            flashing: false,
        }
    }

    #[test]
    fn clicks() {
        assert_eq!(click(&slot(&[]), Some(5)), Click::Launch);
        assert_eq!(click(&slot(&[1]), None), Click::Activate(1));
        assert_eq!(click(&slot(&[1]), Some(9)), Click::Activate(1));
        assert_eq!(click(&slot(&[1]), Some(1)), Click::Minimize(1));
        assert_eq!(click(&slot(&[1, 2, 3]), Some(9)), Click::Pick);
        assert_eq!(click(&slot(&[1, 2]), Some(2)), Click::Pick);
    }

    #[test]
    fn premultiply_fixes_plain_alpha_only() {
        let mut plain = [255, 255, 255, 0, 200, 100, 50, 128];
        premultiply(&mut plain);
        assert_eq!(plain, [0, 0, 0, 0, 100, 50, 25, 128]);
        let mut already = [10, 20, 30, 128, 0, 0, 0, 0];
        premultiply(&mut already);
        assert_eq!(already, [10, 20, 30, 128, 0, 0, 0, 0]);
    }
}
