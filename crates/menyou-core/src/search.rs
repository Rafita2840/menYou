//! The launcher's search: fuzzy matching, ranking, and the history that puts the
//! things you open most often first (T18).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// What a launcher entry is, which decides its label and a small ranking nudge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
    Setting,
    Command,
    Script,
    /// "Ask Claude": hands the query to Claude, below the results.
    Ask,
    /// The calculator's result.
    Calc,
    /// A text in the clipboard history.
    Clip,
    /// A file or folder from the Windows Search index.
    File,
    /// A script in the gallery, to install.
    Gallery,
}

impl Kind {
    /// The word shown on the right of a result.
    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "App",
            Kind::Setting => "Settings",
            Kind::Command => "Command",
            Kind::Script => "Script",
            Kind::Ask => "Claude",
            Kind::Calc => "Copy",
            Kind::Clip => "Paste",
            Kind::File => "File",
            Kind::Gallery => "Install",
        }
    }

    /// Apps first when the match is as good, settings pages last: there are many of
    /// them and they share words.
    fn bonus(self) -> i32 {
        match self {
            Kind::App => 30,
            Kind::Command | Kind::Script => 20,
            Kind::Setting | Kind::Ask | Kind::Calc | Kind::Clip | Kind::Gallery => 0,
            Kind::File => -10,
        }
    }
}

/// One thing the launcher can find and open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What runs it, and what a `shortcuts` entry writes after `run:`: an
    /// AppUserModelID or path, a URI such as `ms-settings:display`,
    /// `command:lock` or `script:hello.ps1`. Also the history's key.
    pub id: String,
    pub name: String,
    /// The second line, such as a script's description; may be empty.
    pub detail: String,
    /// Other words it is found by, such as "wifi" for the network page.
    pub keywords: Vec<String>,
    pub kind: Kind,
}

/// How many results the launcher keeps for one query.
pub const MAX_RESULTS: usize = 50;

/// The entries matching `query`, best first, as indexes into `entries`. An empty
/// query gives the most used entries.
pub fn rank(entries: &[Entry], query: &str, history: &History, now: u64) -> Vec<usize> {
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        let mut used: Vec<(usize, f32)> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let f = history.frecency(&e.id, now);
                (f > 0.0).then_some((i, f))
            })
            .collect();
        used.sort_by(|a, b| b.1.total_cmp(&a.1));
        return used.into_iter().take(MAX_RESULTS).map(|(i, _)| i).collect();
    }
    let mut scored: Vec<(usize, i32)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let text = entry_score(e, &terms)?;
            let used = (history.frecency(&e.id, now) * 12.0).min(240.0) as i32;
            Some((i, text + used + e.kind.bonus()))
        })
        .collect();
    scored.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| entries[a.0].name.len().cmp(&entries[b.0].name.len()))
            .then_with(|| entries[a.0].name.cmp(&entries[b.0].name))
    });
    scored.truncate(MAX_RESULTS);
    scored.into_iter().map(|(i, _)| i).collect()
}

/// Every term must match the name or a keyword; keywords count a little less.
fn entry_score(entry: &Entry, terms: &[&str]) -> Option<i32> {
    let mut total = 0;
    for term in terms {
        let name = score(term, &entry.name);
        let keyword = entry
            .keywords
            .iter()
            .filter_map(|k| score(term, k))
            .max()
            .map(|s| s * 3 / 4);
        total += name.max(keyword)?;
    }
    Some(total)
}

/// How well `query` matches `text`, ignoring case: `None` if its characters are not
/// all in `text` in order. Whole-word and prefix matches beat scattered letters,
/// and letters at the start of words ("vsc" in "Visual Studio Code") count extra.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let original: Vec<char> = text.chars().collect();
    let t: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Some(0);
    }
    // Characters that lowercase to several (rare) would misalign the two; such text
    // is matched without word-start bonuses.
    let aligned = original.len() == t.len();
    let starts: Vec<bool> = (0..t.len())
        .map(|j| aligned && word_start(&original, j))
        .collect();
    let subsequence = fuzzy(&q, &t, &starts)?;
    let lower = t.iter().collect::<String>();
    let needle = q.iter().collect::<String>();
    let whole = if lower == needle {
        1000
    } else if lower.starts_with(&needle) {
        600
    } else if find_word_start(&lower, &needle, &starts) {
        400
    } else if lower.contains(&needle) {
        200
    } else {
        0
    };
    // Shorter names win ties: "Code" over "Code Insiders".
    Some(subsequence + whole - (t.len() as i32 / 4))
}

fn word_start(text: &[char], j: usize) -> bool {
    if j == 0 {
        return true;
    }
    let (prev, here) = (text[j - 1], text[j]);
    (!prev.is_alphanumeric() && here.is_alphanumeric())
        || (prev.is_lowercase() && here.is_uppercase())
        || (prev.is_alphabetic() && here.is_ascii_digit())
}

/// Whether `needle` appears in `haystack` starting at a word start.
fn find_word_start(haystack: &str, needle: &str, starts: &[bool]) -> bool {
    haystack
        .match_indices(needle)
        .any(|(byte, _)| starts.get(haystack[..byte].chars().count()) == Some(&true))
}

/// The best subsequence alignment of `q` in `t`: points per matched letter, more for
/// word starts and runs, less for each letter skipped. O(len(q) × len(t)).
fn fuzzy(q: &[char], t: &[char], starts: &[bool]) -> Option<i32> {
    const MATCH: i32 = 16;
    const START: i32 = 24;
    const FIRST: i32 = 8;
    const RUN: i32 = 16;
    const GAP: i32 = 2;
    const NONE: i32 = i32::MIN / 4;
    let m = t.len();
    if q.len() > m {
        return None;
    }
    let bonus =
        |j: usize| MATCH + if starts[j] { START } else { 0 } + if j == 0 { FIRST } else { 0 };
    // prev[j]: the best score with the previous query letter at text position j.
    let mut prev: Vec<i32> = (0..m)
        .map(|j| {
            if t[j] == q[0] {
                bonus(j) - GAP * j as i32 / 2
            } else {
                NONE
            }
        })
        .collect();
    for &c in &q[1..] {
        let mut next = vec![NONE; m];
        // The best `prev[k] + GAP * k` over k < j - 1, for a jump with a gap.
        let mut best_jump = NONE;
        for j in 1..m {
            if j >= 2 && prev[j - 2] > NONE {
                best_jump = best_jump.max(prev[j - 2] + GAP * (j as i32 - 2));
            }
            if t[j] != c {
                continue;
            }
            let run = if prev[j - 1] > NONE {
                prev[j - 1] + RUN
            } else {
                NONE
            };
            let jump = if best_jump > NONE {
                best_jump - GAP * (j as i32 - 1)
            } else {
                NONE
            };
            let from = run.max(jump);
            if from > NONE {
                next[j] = from + bonus(j);
            }
        }
        prev = next;
    }
    prev.into_iter().filter(|&s| s > NONE).max()
}

/// How often and how lately each entry was opened, kept in
/// `%LOCALAPPDATA%\menyou\launcher-history.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    uses: HashMap<String, Use>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Use {
    count: u32,
    /// Seconds since the Unix epoch.
    last: u64,
}

/// Entries kept in the history; the least used go first.
const KEEP: usize = 200;

impl History {
    /// Reads a history file's text; anything unreadable starts afresh.
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Notes that `id` was opened at `now` (seconds since the Unix epoch).
    pub fn record(&mut self, id: &str, now: u64) {
        let used = self.uses.entry(id.to_owned()).or_insert(Use {
            count: 0,
            last: now,
        });
        used.count = used.count.saturating_add(1);
        used.last = now;
        if self.uses.len() > KEEP {
            let mut scores: Vec<(String, f32)> = self
                .uses
                .keys()
                .map(|k| (k.clone(), self.frecency(k, now)))
                .collect();
            scores.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (k, _) in scores.into_iter().take(self.uses.len() - KEEP) {
                self.uses.remove(&k);
            }
        }
    }

    /// Opens, weighted by how recent the last one was; 0 if never opened.
    pub fn frecency(&self, id: &str, now: u64) -> f32 {
        let Some(used) = self.uses.get(id) else {
            return 0.0;
        };
        const DAY: u64 = 24 * 60 * 60;
        let age = now.saturating_sub(used.last);
        let weight = match age {
            a if a < 4 * 60 * 60 => 4.0,
            a if a < DAY => 3.0,
            a if a < 7 * DAY => 2.0,
            a if a < 30 * DAY => 1.0,
            _ => 0.5,
        };
        used.count.min(20) as f32 * weight
    }

    pub fn len(&self) -> usize {
        self.uses.len()
    }

    pub fn is_empty(&self) -> bool {
        self.uses.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: Kind) -> Entry {
        Entry {
            id: format!("id:{name}"),
            name: name.to_owned(),
            detail: String::new(),
            keywords: Vec::new(),
            kind,
        }
    }

    fn names<'a>(entries: &'a [Entry], ranked: &[usize]) -> Vec<&'a str> {
        ranked.iter().map(|&i| entries[i].name.as_str()).collect()
    }

    #[test]
    fn score_needs_every_letter_in_order() {
        assert!(score("ffx", "Firefox").is_some());
        assert!(score("FIREFOX", "Firefox").is_some());
        assert!(score("xff", "Firefox").is_none());
        assert!(score("firefoxes", "Firefox").is_none());
    }

    #[test]
    fn exact_beats_prefix_beats_word_beats_inside_beats_scattered() {
        let exact = score("code", "Code").unwrap();
        let prefix = score("code", "Code Insiders").unwrap();
        let word = score("code", "Visual Studio Code").unwrap();
        let inside = score("code", "Unicode Viewer").unwrap();
        let scattered = score("code", "Color Desk").unwrap();
        assert!(exact > prefix, "{exact} {prefix}");
        assert!(prefix > word, "{prefix} {word}");
        assert!(word > inside, "{word} {inside}");
        assert!(inside > scattered, "{inside} {scattered}");
    }

    #[test]
    fn initials_beat_scattered_letters() {
        let initials = score("vsc", "Visual Studio Code").unwrap();
        let scattered = score("vsc", "Ovals Cutter").unwrap();
        assert!(initials > scattered, "{initials} {scattered}");
        // camelCase and digits start words too.
        assert!(score("ps", "PowerShell").unwrap() > score("ps", "Paths").unwrap());
    }

    #[test]
    fn rank_matches_all_terms_and_keywords() {
        let mut wifi = entry("Network & internet", Kind::Setting);
        wifi.keywords = vec!["wifi".into(), "ethernet".into()];
        let entries = vec![
            entry("Firefox", Kind::App),
            entry("Windows Terminal", Kind::App),
            wifi,
            entry("Lock", Kind::Command),
        ];
        let history = History::default();
        assert_eq!(
            names(&entries, &rank(&entries, "wifi", &history, 0)),
            ["Network & internet"]
        );
        assert_eq!(
            names(&entries, &rank(&entries, "win term", &history, 0)),
            ["Windows Terminal"]
        );
        assert!(rank(&entries, "zzz", &history, 0).is_empty());
    }

    #[test]
    fn apps_beat_settings_on_the_same_match() {
        let entries = vec![entry("Display", Kind::Setting), entry("Display", Kind::App)];
        let ranked = rank(&entries, "disp", &History::default(), 0);
        assert_eq!(entries[ranked[0]].kind, Kind::App);
    }

    #[test]
    fn used_entries_rise() {
        let entries = vec![entry("Notepad", Kind::App), entry("Notepad++", Kind::App)];
        let mut history = History::default();
        assert_eq!(rank(&entries, "note", &history, 100)[0], 0);
        for _ in 0..5 {
            history.record("id:Notepad++", 100);
        }
        assert_eq!(rank(&entries, "note", &history, 100)[0], 1);
    }

    #[test]
    fn empty_query_lists_the_most_used() {
        let entries = vec![
            entry("A", Kind::App),
            entry("B", Kind::App),
            entry("C", Kind::App),
        ];
        let mut history = History::default();
        history.record("id:C", 0);
        history.record("id:C", 0);
        history.record("id:A", 0);
        history.record("id:gone", 0);
        assert_eq!(
            names(&entries, &rank(&entries, "  ", &history, 10)),
            ["C", "A"]
        );
    }

    #[test]
    fn recent_counts_more_than_old() {
        let mut history = History::default();
        history.record("old", 0);
        history.record("new", 100 * 24 * 60 * 60);
        let now = 100 * 24 * 60 * 60 + 10;
        assert!(history.frecency("new", now) > history.frecency("old", now));
        assert_eq!(history.frecency("never", now), 0.0);
    }

    #[test]
    fn history_round_trips_and_stays_small() {
        let mut history = History::default();
        for i in 0..(KEEP + 20) {
            history.record(&format!("e{i}"), i as u64);
        }
        history.record("e0", 1_000);
        assert_eq!(history.len(), KEEP);
        let back = History::from_json(&history.to_json());
        assert_eq!(back, history);
        assert!(History::from_json("not json").is_empty());
    }
}
