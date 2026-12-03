//! Installed apps as the Start menu lists them: the Apps folder (`shell:AppsFolder`)
//! holds Start menu shortcuts and Store apps alike, each with the id that opens it.
//! Slow (seconds on a cold start), so call from a worker thread with COM initialized.

use menyou_core::search::{Entry, Kind};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

/// Every app in the Apps folder, by id (its parsing name: an AppUserModelID, or a
/// known-folder path for shortcuts without one).
pub fn entries() -> Vec<Entry> {
    match list() {
        Ok(entries) => entries,
        Err(e) => {
            log::warn!("could not list the installed apps: {e}");
            Vec::new()
        }
    }
}

fn list() -> windows::core::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = Vec::new();
    // SAFETY: plain COM calls on live objects; strings are freed after copying.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            let mut fetched = 0;
            if items.Next(&mut one, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = one[0].take() else { break };
            let (Some(id), Some(name)) = (
                name_of(&item, SIGDN_PARENTRELATIVEPARSING),
                name_of(&item, SIGDN_NORMALDISPLAY),
            ) else {
                continue;
            };
            if name.trim().is_empty() || entries.iter().any(|e| e.id.eq_ignore_ascii_case(&id)) {
                continue;
            }
            entries.push(Entry {
                keywords: keywords(&id),
                id,
                name,
                detail: String::new(),
                kind: Kind::App,
            });
        }
    }
    Ok(entries)
}

/// The program's file name for shortcuts ("cmd" finds Command Prompt).
fn keywords(id: &str) -> Vec<String> {
    let file = id.rsplit(['\\', '/']).next().unwrap_or("");
    match file.rsplit_once('.') {
        Some((stem, ext)) if ext.eq_ignore_ascii_case("exe") && file.len() < id.len() => {
            vec![stem.to_owned()]
        }
        _ => Vec::new(),
    }
}

/// # Safety
/// `item` must be a live shell item.
unsafe fn name_of(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the string is freed after it is copied.
    unsafe {
        let name = item.GetDisplayName(kind).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        text
    }
}
