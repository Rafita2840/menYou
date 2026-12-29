//! Opening what the launcher found, or what a shortcut names (T19, T20).

use std::path::{Path, PathBuf};

use menyou_core::apps::is_path;
use menyou_shell::icons::expand;
use menyou_shell::launch::{self, Show};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Shell::SHEmptyRecycleBinW;

use menyou_core::window_action::WindowAction;

use crate::commands::{self, Command};
use crate::{is_uri, scripts};

/// The files and folders some commands open.
#[derive(Clone, Debug)]
pub struct Places {
    pub config: PathBuf,
    pub scripts: PathBuf,
}

/// What happened, for what only the app can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    Done,
    /// The id names nothing MenYou can open, or Windows refused it (logged).
    Failed,
    /// `command:quit`: the app quits.
    Quit,
    /// `command:terminal`: the app brings up its quick terminal.
    Terminal,
    /// `command:clipboard`: the app opens the launcher on the clipboard history.
    Clipboard,
    /// `command:gallery`: the app opens the launcher on the script gallery.
    Gallery,
    /// `command:window-…`: the app does this to the window you were in.
    Window(WindowAction),
}

/// Opens `id`: an AppUserModelID or path, a URI, `command:<name>` or
/// `script:<file name>`. `admin` asks Windows to run it as administrator, for apps
/// and scripts.
pub fn run(id: &str, admin: bool, places: &Places) -> Ran {
    let id = id.trim();
    let result = if id.starts_with("command:") {
        match commands::parse(id) {
            Some(Command::Quit) => return Ran::Quit,
            Some(Command::Terminal) => return Ran::Terminal,
            Some(Command::Clipboard) => return Ran::Clipboard,
            Some(Command::Gallery) => return Ran::Gallery,
            Some(Command::Window(action)) => return Ran::Window(action),
            Some(command) => command_run(command, places),
            None => Err(format!("there is no {id}")),
        }
    } else if id.starts_with("script:") {
        match scripts::file_of(id) {
            Some(name) => script_run(&places.scripts, name, admin),
            None => Err(format!("{id} is not a script name")),
        }
    } else if is_uri(id) {
        open(id, None, "open", Show::Normal, None)
    } else if admin {
        let file = if is_path(id) {
            expand(id)
        } else {
            format!("shell:AppsFolder\\{id}")
        };
        open(&file, None, "runas", Show::Normal, None)
    } else if is_path(id) && Path::new(&expand(id)).is_dir() {
        open(&expand(id), None, "open", Show::Normal, None)
    } else {
        launch::launch(id);
        Ok(())
    };
    match result {
        Ok(()) => Ran::Done,
        Err(e) => {
            log::warn!("could not open {id}: {e}");
            Ran::Failed
        }
    }
}

fn open(
    file: &str,
    params: Option<&str>,
    verb: &str,
    show: Show,
    dir: Option<&str>,
) -> Result<(), String> {
    launch::execute(file, params, verb, show, dir).map_err(|e| e.to_string())
}

fn command_run(command: Command, places: &Places) -> Result<(), String> {
    let shutdown = |args: &str| open("shutdown.exe", Some(args), "open", Show::Hidden, None);
    match command {
        // SAFETY: plain calls with no pointers.
        Command::Lock => unsafe { LockWorkStation() }.map_err(|e| e.to_string()),
        Command::Sleep => {
            // SAFETY: plain call with no pointers.
            if unsafe { SetSuspendState(false, false, false) } {
                Ok(())
            } else {
                Err("Windows refused to sleep".into())
            }
        }
        Command::Restart => shutdown("/r /t 0"),
        Command::ShutDown => shutdown("/s /hybrid /t 0"),
        Command::SignOut => shutdown("/l"),
        Command::EmptyRecycleBin => {
            // Windows asks to confirm, as the Recycle Bin's own menu does.
            // SAFETY: no strings; Windows shows its own dialogs.
            match unsafe { SHEmptyRecycleBinW(None, None, 0) } {
                // Already empty, or the user said no.
                Ok(()) | Err(_) => Ok(()),
            }
        }
        Command::Config => {
            let path = places.config.to_string_lossy().into_owned();
            open(&path, None, "open", Show::Normal, None).or_else(|_| {
                // `.yaml` often has no app; Notepad always opens it.
                open(
                    "notepad.exe",
                    Some(&quote(&path)),
                    "open",
                    Show::Normal,
                    None,
                )
            })
        }
        Command::Scripts => {
            std::fs::create_dir_all(&places.scripts).map_err(|e| e.to_string())?;
            open(
                &places.scripts.to_string_lossy(),
                None,
                "open",
                Show::Normal,
                None,
            )
        }
        Command::Settings => open_settings(&places.config),
        Command::Quit
        | Command::Terminal
        | Command::Clipboard
        | Command::Gallery
        | Command::Window(_) => Ok(()),
    }
}

/// Starts `menyou-settings.exe`, which sits next to `menyou.exe`, on `config`.
pub fn open_settings(config: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Resolved: winget starts MenYou through a link in another folder.
    let settings = std::fs::canonicalize(&exe)
        .unwrap_or(exe)
        .with_file_name("menyou-settings.exe");
    if !settings.is_file() {
        return Err(format!("{} is missing", settings.display()));
    }
    // With MenYou's id, so the app closes when MenYou quits.
    let args = format!(
        "--config {} --menyou {}",
        quote(&config.to_string_lossy()),
        std::process::id()
    );
    open(
        &settings.to_string_lossy(),
        Some(&args),
        "open",
        Show::Normal,
        None,
    )
}

fn script_run(folder: &Path, name: &str, admin: bool) -> Result<(), String> {
    let path = folder.join(name);
    if !path.is_file() {
        return Err(format!("{} is gone", path.display()));
    }
    let file = path.to_string_lossy().into_owned();
    let dir = folder.to_string_lossy().into_owned();
    let mode = scripts::header_of(&path).mode;
    let verb = if admin { "runas" } else { "open" };
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let terminal = mode == scripts::Mode::Terminal;
    match ext.as_str() {
        "ps1" => {
            let keep = if terminal {
                "-NoExit "
            } else {
                "-WindowStyle Hidden "
            };
            let args = format!(
                "-NoProfile -ExecutionPolicy Bypass {keep}-File {}",
                quote(&file)
            );
            let show = if terminal { Show::Normal } else { Show::Hidden };
            open("powershell.exe", Some(&args), verb, show, Some(&dir))
        }
        "bat" | "cmd" if terminal => {
            let args = format!("/k \"{}\"", quote(&file));
            open("cmd.exe", Some(&args), verb, Show::Normal, Some(&dir))
        }
        "bat" | "cmd" => open(&file, None, verb, Show::Hidden, Some(&dir)),
        // Programs, shortcuts and scripts with an app of their own (Python, AutoHotkey)
        // open as a double click would.
        _ => open(&file, None, verb, Show::Normal, Some(&dir)),
    }
}

fn quote(path: &str) -> String {
    format!("\"{path}\"")
}
