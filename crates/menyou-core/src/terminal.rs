//! The quick terminal (T30): which terminal to start, and which open windows are it.

use crate::apps::is_path;

/// Splits a command line into the program and the rest. The program may be in
/// double quotes when its path has spaces.
pub fn split(command: &str) -> (String, String) {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"')
        && let Some((program, args)) = rest.split_once('"')
    {
        return (program.to_owned(), args.trim().to_owned());
    }
    match command.split_once(char::is_whitespace) {
        Some((program, args)) => (program.to_owned(), args.trim().to_owned()),
        None => (command.to_owned(), String::new()),
    }
}

/// The program's file name without folders or `.exe`, lowercased.
fn stem(program: &str) -> String {
    let name = program.rsplit(['\\', '/']).next().unwrap_or(program);
    let name = name.to_ascii_lowercase();
    name.strip_suffix(".exe").map(str::to_owned).unwrap_or(name)
}

/// Whether a window of `app` (an AppUserModelID or executable path, as the bar
/// groups windows) belongs to the terminal started by `program`.
pub fn is_terminal_window(program: &str, app: &str) -> bool {
    let wanted = stem(program);
    // `wt.exe` only starts Windows Terminal, whose windows are WindowsTerminal.exe
    // or the packaged app.
    let windows_terminal = matches!(wanted.as_str(), "wt" | "windowsterminal");
    if is_path(app) {
        let found = stem(app);
        found == wanted || (windows_terminal && found == "windowsterminal")
    } else {
        let id = app.to_ascii_lowercase();
        windows_terminal && id.starts_with("microsoft.windowsterminal")
    }
}

/// The terminal to start when the config names none: Windows Terminal when it
/// is installed, else PowerShell, which every Windows has.
pub fn default_command(windows_terminal_installed: bool) -> &'static str {
    if windows_terminal_installed {
        "wt.exe"
    } else {
        "powershell.exe"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_program_and_arguments() {
        assert_eq!(split("wt.exe"), ("wt.exe".into(), String::new()));
        assert_eq!(
            split("  wezterm start --cwd C:\\ "),
            ("wezterm".into(), "start --cwd C:\\".into())
        );
        assert_eq!(
            split("\"C:\\Program Files\\Alacritty\\alacritty.exe\" -e pwsh"),
            (
                "C:\\Program Files\\Alacritty\\alacritty.exe".into(),
                "-e pwsh".into()
            )
        );
    }

    #[test]
    fn finds_the_terminal_windows() {
        let wt_app = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App";
        assert!(is_terminal_window("wt.exe", wt_app));
        assert!(is_terminal_window(
            "wt",
            r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.21\WindowsTerminal.exe"
        ));
        assert!(!is_terminal_window("powershell.exe", wt_app));
        assert!(is_terminal_window(
            "powershell.exe",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        ));
        assert!(is_terminal_window(
            r"C:\Program Files\WezTerm\wezterm-gui.exe",
            r"c:\program files\wezterm\WEZTERM-GUI.EXE"
        ));
        assert!(!is_terminal_window("wezterm", r"C:\x\wezterm-gui.exe"));
        assert!(!is_terminal_window("wt.exe", r"C:\x\notepad.exe"));
    }

    #[test]
    fn default_prefers_windows_terminal() {
        assert_eq!(default_command(true), "wt.exe");
        assert_eq!(default_command(false), "powershell.exe");
    }
}
