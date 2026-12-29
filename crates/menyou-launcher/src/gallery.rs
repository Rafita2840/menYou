//! The script command gallery (Phase 4): ready-made script commands that ship inside
//! MenYou and install into the scripts folder from the launcher.
//!
//! The scripts live in the repository's `gallery` folder; anyone can add one with a
//! pull request. They are plain text built into `menyou.exe`, so the gallery works
//! offline and costs nothing until it is opened.

use std::path::Path;

use menyou_core::search::{Entry, Kind};

use crate::scripts;

/// File name and text of every gallery script.
pub const SCRIPTS: &[(&str, &str)] = &[
    (
        "copy-guid.ps1",
        include_str!("../../../gallery/copy-guid.ps1"),
    ),
    (
        "copy-timestamp.ps1",
        include_str!("../../../gallery/copy-timestamp.ps1"),
    ),
    (
        "dark-mode.ps1",
        include_str!("../../../gallery/dark-mode.ps1"),
    ),
    (
        "disk-space.ps1",
        include_str!("../../../gallery/disk-space.ps1"),
    ),
    (
        "hidden-files.ps1",
        include_str!("../../../gallery/hidden-files.ps1"),
    ),
    (
        "internet-check.ps1",
        include_str!("../../../gallery/internet-check.ps1"),
    ),
    ("my-ip.ps1", include_str!("../../../gallery/my-ip.ps1")),
    (
        "screen-off.ps1",
        include_str!("../../../gallery/screen-off.ps1"),
    ),
];

/// The gallery as launcher rows: `gallery:<file>`, its title, and its description.
/// `installed` tells which are in the scripts folder already.
pub fn entries(installed: impl Fn(&str) -> bool) -> Vec<Entry> {
    SCRIPTS
        .iter()
        .map(|&(file, text)| {
            let header = scripts::parse_header(text);
            let title = header.title.unwrap_or_else(|| file.to_owned());
            let detail = if installed(file) {
                format!("Installed \u{00B7} {}", header.description)
            } else {
                header.description
            };
            let mut keywords = header.keywords;
            keywords.push(file.to_owned());
            Entry {
                id: format!("gallery:{file}"),
                name: title,
                detail,
                keywords,
                kind: Kind::Gallery,
            }
        })
        .collect()
}

/// What installing did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installed {
    /// Written to the scripts folder; it is a launcher command from now on.
    New,
    /// A file of that name is there already, and is left alone.
    AlreadyThere,
}

/// Copies `gallery:<file>` into `folder`.
pub fn install(id: &str, folder: &Path) -> Result<Installed, String> {
    let file = id
        .strip_prefix("gallery:")
        .ok_or_else(|| format!("{id} is not a gallery script"))?;
    let (_, text) = SCRIPTS
        .iter()
        .find(|(name, _)| *name == file)
        .ok_or_else(|| format!("the gallery has no {file}"))?;
    let target = folder.join(file);
    if target.exists() {
        return Ok(Installed::AlreadyThere);
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // PowerShell 5 reads a file without a byte order mark as the system code page.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend(text.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes());
    std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(Installed::New)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gallery_script_has_a_header_and_is_listed() {
        for (file, text) in SCRIPTS {
            assert!(scripts::is_script(file), "{file}");
            let header = scripts::parse_header(text);
            assert!(header.title.is_some(), "{file} has no title");
            assert!(!header.description.is_empty(), "{file} has no description");
        }
        let entries = entries(|f| f == "my-ip.ps1");
        assert_eq!(entries.len(), SCRIPTS.len());
        let ip = entries
            .iter()
            .find(|e| e.id == "gallery:my-ip.ps1")
            .unwrap();
        assert!(ip.detail.starts_with("Installed"));
    }

    #[test]
    fn every_file_in_the_gallery_folder_is_built_in() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gallery");
        for file in std::fs::read_dir(dir).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            if scripts::is_script(&name) {
                assert!(
                    SCRIPTS.iter().any(|(f, _)| *f == name),
                    "add {name} to gallery::SCRIPTS"
                );
            }
        }
    }

    #[test]
    fn install_writes_once() {
        let dir = std::env::temp_dir().join(format!("menyou-gallery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(install("gallery:copy-guid.ps1", &dir), Ok(Installed::New));
        assert_eq!(
            install("gallery:copy-guid.ps1", &dir),
            Ok(Installed::AlreadyThere)
        );
        let bytes = std::fs::read(dir.join("copy-guid.ps1")).unwrap();
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert!(install("gallery:nope.ps1", &dir).is_err());
        assert!(install("copy-guid.ps1", &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
