//! Script commands (D9, T20): every script in the scripts folder is a launcher
//! command, named by a small header in its comments:
//!
//! ```text
//! # @menyou.title Say hello
//! # @menyou.description Shows a greeting
//! # @menyou.mode terminal
//! # @menyou.keywords greet hi
//! ```
//!
//! Any comment style works (`#`, `//`, `REM`, `::`, `--`); only the `@menyou.` part
//! counts. Without a title, the file's name is used.

use std::path::Path;

use menyou_core::search::{Entry, Kind};

/// The file types listed as scripts.
pub const EXTENSIONS: &[&str] = &[
    "ps1", "bat", "cmd", "py", "pyw", "js", "vbs", "ahk", "exe", "lnk",
];

/// Lines read for the header.
const HEADER_LINES: usize = 40;

/// How a script runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// No window (the default).
    #[default]
    Silent,
    /// In a console window that stays open, to read its output.
    Terminal,
}

/// What a script's header says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub title: Option<String>,
    pub description: String,
    pub mode: Mode,
    pub keywords: Vec<String>,
}

/// Reads the `@menyou.` lines at the top of a script.
pub fn parse_header(text: &str) -> Header {
    let mut header = Header::default();
    for line in text.lines().take(HEADER_LINES) {
        let Some(at) = line.find("@menyou.") else {
            continue;
        };
        let rest = &line[at + "@menyou.".len()..];
        let (key, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let value = value.trim();
        match key.to_ascii_lowercase().as_str() {
            "title" if !value.is_empty() => header.title = Some(value.to_owned()),
            "description" => header.description = value.to_owned(),
            "mode" => {
                header.mode = if value.eq_ignore_ascii_case("terminal") {
                    Mode::Terminal
                } else {
                    Mode::Silent
                }
            }
            "keywords" => {
                header.keywords = value.split_whitespace().map(str::to_owned).collect();
            }
            _ => {}
        }
    }
    header
}

/// Whether a file in the scripts folder is listed.
pub fn is_script(name: &str) -> bool {
    !name.starts_with(['.', '_'])
        && name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)))
}

/// Whether a file's header can be read as text.
fn is_text(name: &str) -> bool {
    !name.to_ascii_lowercase().ends_with(".exe") && !name.to_ascii_lowercase().ends_with(".lnk")
}

/// The id of the script `name` (a file name in the scripts folder).
pub fn id(name: &str) -> String {
    format!("script:{name}")
}

/// The file name a `script:<name>` id names. Never a path: a name with a folder in
/// it is refused, so an id can't reach outside the scripts folder.
pub fn file_of(id: &str) -> Option<&str> {
    let name = id.strip_prefix("script:")?.trim();
    (!name.is_empty() && !name.contains(['\\', '/', ':']) && name != ".." && is_script(name))
        .then_some(name)
}

/// The scripts in `folder` as launcher entries, by name. A missing folder has none.
pub fn entries(folder: &Path) -> Vec<Entry> {
    let Ok(dir) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = dir
        .filter_map(Result::ok)
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|f| f.file_name().into_string().ok())
        .filter(|name| is_script(name))
        .map(|name| {
            let header = if is_text(&name) {
                header_of(&folder.join(&name))
            } else {
                Header::default()
            };
            Entry {
                id: id(&name),
                name: header.title.unwrap_or_else(|| stem(&name).to_owned()),
                detail: header.description,
                keywords: header.keywords,
                kind: Kind::Script,
            }
        })
        .collect();
    entries.sort_by_key(|e| e.name.to_lowercase());
    entries
}

/// The header of the script at `path`, reading only its start.
pub fn header_of(path: &Path) -> Header {
    use std::io::Read;
    let mut start = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.take(8 * 1024).read_to_end(&mut start);
    }
    // PowerShell scripts saved by Windows PowerShell are often UTF-16.
    let text = if start.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = start[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&start).into_owned()
    };
    parse_header(&text)
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_in_any_comment_style() {
        let header = parse_header(
            "#!/usr/bin/env python\n# @menyou.title Say hello\n# @menyou.description Shows a greeting\n# @menyou.mode Terminal\n# @menyou.keywords greet  hi\nprint('hi')\n",
        );
        assert_eq!(
            header,
            Header {
                title: Some("Say hello".into()),
                description: "Shows a greeting".into(),
                mode: Mode::Terminal,
                keywords: vec!["greet".into(), "hi".into()],
            }
        );
        let bat =
            parse_header("@echo off\r\nREM @menyou.title Clean temp\r\n:: @menyou.mode silent\r\n");
        assert_eq!(bat.title.as_deref(), Some("Clean temp"));
        assert_eq!(bat.mode, Mode::Silent);
        assert_eq!(parse_header("echo hi").title, None);
    }

    #[test]
    fn header_only_at_the_top() {
        let mut text = "\n".repeat(HEADER_LINES);
        text.push_str("# @menyou.title Too late\n");
        assert_eq!(parse_header(&text).title, None);
    }

    #[test]
    fn which_files_are_scripts() {
        assert!(is_script("hello.ps1"));
        assert!(is_script("Build.CMD"));
        assert!(!is_script("notes.txt"));
        assert!(!is_script(".hidden.ps1"));
        assert!(!is_script("_draft.ps1"));
        assert!(!is_script("noextension"));
    }

    #[test]
    fn ids_stay_inside_the_folder() {
        assert_eq!(file_of("script:hello.ps1"), Some("hello.ps1"));
        assert_eq!(file_of(&id("a b.bat")), Some("a b.bat"));
        assert_eq!(file_of("script:..\\x.ps1"), None);
        assert_eq!(file_of("script:C:\\x.ps1"), None);
        assert_eq!(file_of("script:sub/x.ps1"), None);
        assert_eq!(file_of("script:x.txt"), None);
        assert_eq!(file_of("hello.ps1"), None);
    }

    #[test]
    fn folder_listing() {
        let dir = std::env::temp_dir().join(format!("menyou-scripts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.ps1"), "# @menyou.title Backup\n").unwrap();
        std::fs::write(dir.join("a.bat"), "echo hi").unwrap();
        std::fs::write(dir.join("readme.md"), "# @menyou.title No").unwrap();
        let entries = entries(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "Backup"]);
        assert_eq!(entries[1].id, "script:b.ps1");
        assert!(super::entries(Path::new("/no/such/folder")).is_empty());
    }
}
