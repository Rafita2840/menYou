//! Rewriting one top-level key of the config file's text, such as the `pinned:`
//! list, so that pinning from the bar and saving from the settings app keep the
//! user's comments and the rest of the file as written (T11, T26).

use serde::Serialize;

#[derive(Serialize)]
struct Pinned<'a> {
    pinned: &'a [String],
}

/// `text` with its top-level `pinned:` block replaced by `pinned`, or the block
/// added at the end when there is none.
pub fn set_pinned(text: &str, pinned: &[String]) -> String {
    let block = if pinned.is_empty() {
        "pinned: []\n".to_owned()
    } else {
        serde_yaml_ng::to_string(&Pinned { pinned }).unwrap_or_default()
    };
    set_block(text, "pinned", Some(&block))
}

/// `text` with its top-level `key:` block replaced by `block` (the key and its
/// value, as YAML ending in a newline), or the block added at the end when there
/// is none. `None` removes the key's block.
pub fn set_block(text: &str, key: &str, block: Option<&str>) -> String {
    let block = block.unwrap_or_default();
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let Some(start) = lines.iter().position(|l| is_key(l, key)) else {
        let mut out = text.to_owned();
        if !out.is_empty() && !out.ends_with('\n') && !block.is_empty() {
            out.push('\n');
        }
        out.push_str(block);
        return out;
    };
    // The block runs while lines are indented, list items at column 0, or blank;
    // blank lines at its end belong to what follows.
    let mut end = start + 1;
    while end < lines.len() && continues(lines[end]) {
        end += 1;
    }
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let mut out: String = lines[..start].concat();
    out.push_str(block);
    out.push_str(&lines[end..].concat());
    out
}

fn is_key(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with(':'))
}

fn continues(line: &str) -> bool {
    line.trim().is_empty() || line.starts_with([' ', '\t', '-'])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn replaces_the_block_and_keeps_the_rest() {
        let text = "# mine\nbar:\n  height: 40 # tall\npinned:\n  - a.exe\n  # old\n  - b.exe\n\n# after\nother: 1\n";
        let out = set_pinned(text, &list(&[r"C:\x\c.exe", "App!Id"]));
        assert!(
            out.starts_with("# mine\nbar:\n  height: 40 # tall\npinned:\n"),
            "{out}"
        );
        assert!(out.ends_with("\n\n# after\nother: 1\n"), "{out}");
        assert!(!out.contains("b.exe"));
    }

    #[test]
    fn block_with_items_at_column_zero() {
        let out = set_pinned("pinned:\n- a\n- b\nbar:\n  height: 40\n", &list(&["c"]));
        assert_eq!(out, "pinned:\n- c\nbar:\n  height: 40\n");
    }

    #[test]
    fn adds_the_block_when_missing() {
        assert_eq!(
            set_pinned("bar:\n  height: 40", &list(&["x"])),
            "bar:\n  height: 40\npinned:\n- x\n"
        );
        assert_eq!(set_pinned("", &[]), "pinned: []\n");
    }

    #[test]
    fn flow_list_and_empty() {
        let out = set_pinned("pinned: [a, b]\nbar: {}\n", &[]);
        assert_eq!(out, "pinned: []\nbar: {}\n");
    }

    #[test]
    fn result_parses_with_the_new_list() {
        let pins = list(&[
            r"C:\Program Files\Odd: name\app.exe",
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            "#hash",
        ]);
        let out = set_pinned(&Config::default_file(), &pins);
        let config = Config::from_yaml(&out).unwrap();
        assert_eq!(config.pinned, pins);
        assert_eq!(config.bar, Config::default().bar);
    }

    #[test]
    fn other_keys_are_set_and_removed() {
        let text = "# top\nbar:\n  height: 40\n  # in bar\nterminal: wt.exe # mine\npinned: []\n";
        let out = set_block(text, "bar", Some("bar:\n  height: 30\n"));
        assert_eq!(
            out,
            "# top\nbar:\n  height: 30\nterminal: wt.exe # mine\npinned: []\n"
        );
        let out = set_block(&out, "terminal", None);
        assert_eq!(out, "# top\nbar:\n  height: 30\npinned: []\n");
        assert_eq!(set_block("a: 1", "theme", None), "a: 1");
    }

    #[test]
    fn a_key_that_only_starts_with_pinned_is_left_alone() {
        let out = set_pinned("pinned_extra: 1\n", &list(&["a"]));
        assert_eq!(out, "pinned_extra: 1\npinned:\n- a\n");
    }
}
