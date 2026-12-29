//! File search for the launcher (Phase 4), through the Windows Search index.
//!
//! Only names are matched, only in the user's folder, and only what the index
//! already holds, so a search costs the indexer a lookup and MenYou no disk walk.
//! It runs on the launcher's worker thread while you type; nothing is kept.

use windows::Storage::Search::{FolderDepth, IndexerOption, QueryOptions};
use windows::Storage::{IStorageItem, StorageFolder};
use windows::core::{HSTRING, Interface};

/// One file or folder found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// The query for names containing every word of `text`, in Windows' Advanced
/// Query Syntax.
fn filter(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            let word: String = word.chars().filter(|c| *c != '"').collect();
            format!("System.FileName:~=\"{word}\"")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Up to `max` files and folders under the user's folder whose names contain every
/// word of `text`.
pub fn search(text: &str, max: u32) -> windows::core::Result<Vec<Found>> {
    let Some(home) = std::env::var_os("USERPROFILE") else {
        return Ok(Vec::new());
    };
    let words = filter(text);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let home = HSTRING::from(home.to_string_lossy().as_ref());
    let folder = StorageFolder::GetFolderFromPathAsync(&home)?.join()?;
    let options = QueryOptions::new()?;
    options.SetFolderDepth(FolderDepth::Deep)?;
    options.SetIndexerOption(IndexerOption::OnlyUseIndexerAndOptimizeForIndexedProperties)?;
    options.SetUserSearchFilter(&HSTRING::from(words))?;
    let query = folder.CreateItemQueryWithOptions(&options)?;
    let items = query.GetItemsAsync(0, max)?.join()?;
    let mut found = Vec::with_capacity(items.Size()? as usize);
    for item in items {
        found.push(describe(&item)?);
    }
    Ok(found)
}

fn describe(item: &IStorageItem) -> windows::core::Result<Found> {
    let folder = item.cast::<windows::Storage::IStorageFolder>().is_ok();
    Ok(Found {
        name: item.Name()?.to_string_lossy(),
        path: item.Path()?.to_string_lossy(),
        folder,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_be_in_the_name() {
        assert_eq!(
            filter("tax  \"2024"),
            "System.FileName:~=\"tax\" System.FileName:~=\"2024\""
        );
        assert_eq!(filter("   "), "");
    }
}
