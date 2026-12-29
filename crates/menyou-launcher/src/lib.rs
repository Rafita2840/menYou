//! What the launcher finds and how it opens it (T17, T19, T20): installed apps
//! (Start menu programs and Store apps, through the Apps folder), Windows' settings
//! pages, system and MenYou commands, and script commands.
//!
//! The lists of settings pages and commands and the script headers are plain Rust
//! and tested on any OS; finding apps and running things is Windows-only.

pub mod commands;
pub mod gallery;
pub mod scripts;
pub mod settings;

#[cfg(windows)]
pub mod apps;
#[cfg(windows)]
mod run;

#[cfg(windows)]
pub use run::{Places, Ran, open_settings, run};

use std::path::Path;

use menyou_core::search::{Entry, Kind};

/// Everything but the apps: settings pages, commands and the scripts in `scripts`.
pub fn fixed_entries(scripts: &Path) -> Vec<Entry> {
    let mut entries = commands::entries();
    entries.extend(scripts::entries(scripts));
    entries.extend(settings::entries());
    entries
}

/// The row under every search that hands the query to Claude: a new chat with the
/// query filled in, ready to send. `desktop` opens it in the Claude app through its
/// `claude://` links, else on claude.ai. `None` for an empty query.
pub fn ask_claude(query: &str, desktop: bool) -> Option<Entry> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let base = if desktop {
        "claude://claude.ai/new"
    } else {
        "https://claude.ai/new"
    };
    Some(Entry {
        id: format!("{base}?q={}", percent_encode(query)),
        name: format!("Ask Claude \u{201C}{query}\u{201D}"),
        detail: String::new(),
        keywords: Vec::new(),
        kind: Kind::Ask,
    })
}

/// Encodes text for a URL's query: everything but letters, digits and `-_.~` as
/// `%XX` bytes of its UTF-8.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Whether `id` is a URI such as `ms-settings:display` or `https://…`, rather than an
/// app or a path (`C:\…` has a one-letter scheme, so it is a path).
pub fn is_uri(id: &str) -> bool {
    let Some((scheme, _)) = id.split_once(':') else {
        return false;
    };
    scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !matches!(scheme, "command" | "script")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_claude_encodes_the_query() {
        let entry = ask_claude("  what's 2+2 & café?  ", false).unwrap();
        assert_eq!(
            entry.id,
            "https://claude.ai/new?q=what%27s%202%2B2%20%26%20caf%C3%A9%3F"
        );
        assert!(is_uri(&entry.id));
        assert_eq!(entry.kind, Kind::Ask);
        let app = ask_claude("hi", true).unwrap();
        assert_eq!(app.id, "claude://claude.ai/new?q=hi");
        assert!(is_uri(&app.id));
        assert!(ask_claude("   ", true).is_none());
    }

    #[test]
    fn uris_and_not() {
        assert!(is_uri("ms-settings:display"));
        assert!(is_uri("https://example.com"));
        assert!(is_uri("ms-settings:"));
        assert!(!is_uri("C:\\Windows\\notepad.exe"));
        assert!(!is_uri("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"));
        assert!(!is_uri("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\cmd.exe"));
        assert!(!is_uri("command:lock"));
        assert!(!is_uri("script:a.ps1"));
    }
}
