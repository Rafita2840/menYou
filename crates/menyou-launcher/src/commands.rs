//! System commands and MenYou's own, written `command:<name>` (T19).

use menyou_core::search::{Entry, Kind};
use menyou_core::window_action::{ACTIONS, WindowAction};

/// A command the launcher can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Lock,
    Sleep,
    Restart,
    ShutDown,
    SignOut,
    EmptyRecycleBin,
    /// Opens MenYou's config file in its editor.
    Config,
    /// Opens the folder MenYou reads script commands from.
    Scripts,
    /// Opens the settings app (T26).
    Settings,
    /// Brings up the quick terminal, or starts it (T30).
    Terminal,
    /// Quits MenYou; the Windows taskbar comes back.
    Quit,
    /// Opens the launcher on the clipboard history.
    Clipboard,
    /// Opens the gallery of ready-made script commands.
    Gallery,
    /// Does something to the window you were in (`command:window-<name>`).
    Window(WindowAction),
}

/// Name in `command:<name>`, the command, what is shown, and other words.
const COMMANDS: &[(&str, Command, &str, &str)] = &[
    ("lock", Command::Lock, "Lock", "lock screen away win+l"),
    ("sleep", Command::Sleep, "Sleep", "suspend standby"),
    ("restart", Command::Restart, "Restart", "reboot"),
    (
        "shutdown",
        Command::ShutDown,
        "Shut down",
        "power off turn off",
    ),
    ("signout", Command::SignOut, "Sign out", "log off logout"),
    (
        "emptyrecyclebin",
        Command::EmptyRecycleBin,
        "Empty Recycle Bin",
        "trash delete",
    ),
    (
        "config",
        Command::Config,
        "Edit MenYou config file",
        "menyou yaml file text",
    ),
    (
        "settings",
        Command::Settings,
        "Open MenYou settings",
        "menyou config configuration preferences options theme look bar",
    ),
    (
        "scripts",
        Command::Scripts,
        "Open MenYou scripts folder",
        "menyou script commands",
    ),
    (
        "terminal",
        Command::Terminal,
        "Quick terminal",
        "quick terminal console shell command prompt cmd powershell",
    ),
    (
        "clipboard",
        Command::Clipboard,
        "Clipboard history",
        "clipboard history copied paste copy",
    ),
    (
        "gallery",
        Command::Gallery,
        "Script command gallery",
        "menyou scripts extensions gallery store plugins install more",
    ),
    ("quit", Command::Quit, "Quit MenYou", "menyou exit close"),
];

/// The command a `command:<name>` id names.
pub fn parse(id: &str) -> Option<Command> {
    let name = id.strip_prefix("command:")?.trim();
    if let Some(action) = WindowAction::parse(name) {
        return Some(Command::Window(action));
    }
    COMMANDS
        .iter()
        .find(|(n, ..)| n.eq_ignore_ascii_case(name))
        .map(|&(_, c, ..)| c)
}

/// The commands as launcher entries.
pub fn entries() -> Vec<Entry> {
    COMMANDS
        .iter()
        .map(|&(name, _, title, keywords)| Entry {
            id: format!("command:{name}"),
            name: title.to_owned(),
            detail: String::new(),
            keywords: keywords.split_whitespace().map(str::to_owned).collect(),
            kind: Kind::Command,
        })
        .chain(ACTIONS.iter().map(|&(name, _, title, keywords)| Entry {
            id: format!("command:window-{name}"),
            name: title.to_owned(),
            detail: String::new(),
            keywords: keywords.split_whitespace().map(str::to_owned).collect(),
            kind: Kind::Command,
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_parses_back() {
        for e in entries() {
            assert!(parse(&e.id).is_some(), "{}", e.id);
        }
        assert_eq!(parse("command:Lock"), Some(Command::Lock));
        assert_eq!(parse("command:nope"), None);
        assert_eq!(parse("lock"), None);
        assert_eq!(
            parse("command:window-left"),
            Some(Command::Window(WindowAction::LeftHalf))
        );
    }

    #[test]
    fn config_finds_the_settings_app_first() {
        use menyou_core::search::{History, rank};
        let entries = entries();
        for query in ["menyou config", "config", "settings", "menyou settings"] {
            let first = rank(&entries, query, &History::default(), 0)[0];
            assert_eq!(entries[first].id, "command:settings", "{query}");
        }
        let first = rank(&entries, "config file", &History::default(), 0)[0];
        assert_eq!(entries[first].id, "command:config");
    }
}
