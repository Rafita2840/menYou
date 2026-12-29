//! The config file (`%USERPROFILE%\.config\menyou\config.yaml`).
//!
//! Every key is documented in `docs/CONFIG.md`. A new key goes into these
//! types, the settings app and that doc in the same pull request. The doc
//! comments here become the descriptions in the generated JSON Schema.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value};

use crate::hotkey::Hotkey;
use crate::look::{Accent, Background, Text};

/// The MenYou config file. Missing keys take their defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The bar on each monitor.
    pub bar: Bar,
    /// Apps kept on the bar, in order: each an AppUserModelID (such as
    /// `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`) or the path of a program or shortcut.
    pub pinned: Vec<String>,
    /// The search window.
    pub launcher: Launcher,
    /// Global keyboard shortcuts, each opening one thing the launcher can open.
    pub shortcuts: Vec<Shortcut>,
    /// A theme for the bar's look: `glass`, `solid`, `light`, `oled`, or the name of a
    /// file in the `themes` folder next to this file. Keys set here win over it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub theme: String,
    /// The quick terminal's command line, such as `wezterm-gui.exe` or
    /// `"C:\\Program Files\\Alacritty\\alacritty.exe" -e pwsh`. Empty: Windows
    /// Terminal when installed, else PowerShell. `command:terminal` brings it up.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub terminal: String,
    /// Start MenYou when you sign in to Windows. MenYou keeps Windows' own startup
    /// entry in step with this key.
    #[serde(skip_serializing_if = "is_false")]
    pub start_with_windows: bool,
}

/// The launcher: a search window for apps, settings pages, commands and scripts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Launcher {
    /// The shortcut that opens and closes the launcher, such as `ctrl+alt+space`.
    pub hotkey: String,
    /// How many copied texts the launcher's clipboard history keeps, newest first;
    /// `0` turns it off. Kept in memory only, never written to disk.
    #[schemars(range(max = 200))]
    pub clipboard_history: u32,
    /// Whether the launcher also finds files and folders in your user folder, through
    /// the Windows Search index.
    pub file_search: bool,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.to_owned(),
            clipboard_history: DEFAULT_CLIPBOARD_HISTORY,
            file_search: true,
        }
    }
}

/// Copied texts kept when the config names no number.
pub const DEFAULT_CLIPBOARD_HISTORY: u32 = 25;
/// The most copied texts the clipboard history keeps.
pub const MAX_CLIPBOARD_HISTORY: u32 = 200;

/// The launcher's shortcut when the config names none.
pub const DEFAULT_HOTKEY: &str = "ctrl+alt+space";

/// A global keyboard shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    /// The keys, such as `ctrl+alt+t`: ctrl, alt, shift and win, plus one key.
    pub keys: String,
    /// What it opens: an AppUserModelID or the path of a program, shortcut, file or
    /// folder, a URI such as `ms-settings:display`, `command:<name>` (such as
    /// `command:lock`) or `script:<file name>`. The launcher's Ctrl+Shift+C copies
    /// the result's.
    pub run: String,
}

/// The bar on each monitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    /// Screen edge the bar sits on.
    pub position: Edge,
    /// Height in pixels at 100% scaling.
    #[schemars(range(min = 24, max = 128))]
    pub height: u32,
    /// Where the app icons line up.
    pub alignment: Alignment,
    /// What the start button opens.
    pub start_button: StartButton,
    /// What is drawn behind the bar: glass, a solid colour, a gradient or nothing.
    // Left out of a new file while it is the default, so a theme can set it.
    #[serde(skip_serializing_if = "is_default")]
    pub background: Background,
    /// The colour of the bar's text and glyphs: auto, light or dark.
    #[serde(skip_serializing_if = "is_default")]
    pub text: Text,
    /// The colour of the start button and the active app's line: `windows` or #RRGGBB.
    #[serde(skip_serializing_if = "is_default")]
    pub accent: Accent,
    /// Whether windows animate as they minimize and restore. Windows aims the
    /// animation at its own hidden taskbar, so it plays towards the centre of the
    /// screen; `false` turns it off while MenYou runs.
    #[serde(skip_serializing_if = "is_true")]
    pub minimize_animation: bool,
    /// How a button shows that its app has several windows: stack, number or off.
    #[serde(skip_serializing_if = "is_default")]
    pub window_count: WindowCount,
    /// Whether scrolling the mouse wheel over the bar switches virtual desktops:
    /// down or right for the next one, up or left for the previous one.
    #[serde(skip_serializing_if = "is_true")]
    pub scroll_desktops: bool,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            position: Edge::Bottom,
            height: 48,
            alignment: Alignment::Center,
            start_button: StartButton::Launcher,
            background: Background::default(),
            text: Text::Auto,
            accent: Accent::Windows,
            minimize_animation: true,
            window_count: WindowCount::Stack,
            scroll_desktops: true,
        }
    }
}

fn is_true(value: &bool) -> bool {
    *value
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// A screen edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Bottom,
    Top,
}

/// How the app icons line up on the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    Left,
    Center,
}

/// What the start button opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StartButton {
    /// MenYou's launcher.
    Launcher,
    /// Windows' Start menu.
    Windows,
}

/// How an app's button shows that it has more than one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum WindowCount {
    /// Like Windows: a second plate stacked behind the button's highlight.
    #[default]
    Stack,
    /// A badge with the number of windows at the icon's top right.
    Number,
    /// Nothing.
    Off,
}

/// Smallest and largest bar height in pixels at 100% scaling.
pub const HEIGHT_RANGE: std::ops::RangeInclusive<u32> = 24..=128;

/// Why a config file was refused. The message names the line when the YAML says it.
#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// A part of the config that can be exported to a file and imported from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// The bar's place, size and buttons; not its look (themes do that).
    Bar,
    /// The launcher's keys, the shortcuts and the quick terminal.
    Shortcuts,
    /// Everything but the pinned apps.
    All,
}

/// The `bar` keys that are the look, left to themes.
const LOOK_KEYS: [&str; 3] = ["background", "text", "accent"];

impl Section {
    /// The top-level keys this section holds; empty for everything.
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Bar => &["bar"],
            Self::Shortcuts => &["launcher", "shortcuts", "terminal"],
            Self::All => &[],
        }
    }
}

impl Config {
    /// Parses a config file's text. An empty file gives the defaults.
    pub fn from_yaml(text: &str) -> Result<Self, ConfigError> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        let config: Self = serde_yaml_ng::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        config.check()?;
        Ok(config)
    }

    /// Parses a config file's text with its theme laid under it. `load` reads
    /// the text of a theme file by name.
    pub fn from_yaml_themed(
        text: &str,
        load: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        // Parsed alone first, so mistakes in the file itself name their line.
        let plain = Self::from_yaml(text)?;
        let name = plain.theme.trim();
        if name.is_empty() {
            return Ok(plain);
        }
        let theme = crate::theme::text_of(name, load)?;
        let merged = crate::theme::merge(text, &theme)?;
        let config: Self = serde_yaml_ng::from_value(merged)
            .map_err(|e| ConfigError(format!("theme `{name}`: {e}")))?;
        config.check()?;
        Ok(config)
    }

    /// The section as a file of its own: the same keys the config file uses.
    pub fn section_yaml(&self, section: Section) -> String {
        let value = serde_yaml_ng::to_value(self).unwrap_or(Value::Null);
        let value = match (section, value) {
            // Pinned apps are mostly paths on this PC, which mean nothing on another.
            (Section::All, Value::Mapping(mut all)) => {
                all.remove("pinned");
                Value::Mapping(all)
            }
            (_, Value::Mapping(all)) => {
                let mut part = Mapping::new();
                for &key in section.keys() {
                    if let Some(mut value) = all.get(key).cloned() {
                        if key == "bar"
                            && let Value::Mapping(bar) = &mut value
                        {
                            for look in LOOK_KEYS {
                                bar.remove(look);
                            }
                        }
                        part.insert(Value::from(key), value);
                    }
                }
                Value::Mapping(part)
            }
            (_, other) => other,
        };
        serde_yaml_ng::to_string(&value).unwrap_or_default()
    }

    /// This config with the section from `text` (a file from
    /// [`Self::section_yaml`], or a whole config) laid over it. Keys outside the
    /// section are ignored; for everything, the file replaces the config but for
    /// the pinned apps, which are mostly paths on this PC.
    pub fn with_section(&self, section: Section, text: &str) -> Result<Self, ConfigError> {
        if section == Section::All {
            // This PC's pinned apps stay.
            let mut config = Self::from_yaml(text)?;
            config.pinned.clone_from(&self.pinned);
            return Ok(config);
        }
        let incoming: Value =
            serde_yaml_ng::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        let Value::Mapping(incoming) = incoming else {
            return Err(ConfigError("the file is not a list of keys".into()));
        };
        let Value::Mapping(mut current) =
            serde_yaml_ng::to_value(self).map_err(|e| ConfigError(e.to_string()))?
        else {
            return Err(ConfigError("the config is not a list of keys".into()));
        };
        let mut found = false;
        for &key in section.keys() {
            let Some(value) = incoming.get(key) else {
                continue;
            };
            found = true;
            match (key, value, current.get_mut(key)) {
                // The bar's keys one by one, keeping the look.
                ("bar", Value::Mapping(new), Some(Value::Mapping(bar))) => {
                    for (k, v) in new {
                        if !LOOK_KEYS.iter().any(|look| k.as_str() == Some(look)) {
                            bar.insert(k.clone(), v.clone());
                        }
                    }
                }
                _ => {
                    current.insert(Value::from(key), value.clone());
                }
            }
        }
        if !found {
            return Err(ConfigError(format!(
                "the file has none of {}",
                section.keys().join(", ")
            )));
        }
        let text = serde_yaml_ng::to_string(&current).map_err(|e| ConfigError(e.to_string()))?;
        Self::from_yaml(&text)
    }

    fn check(&self) -> Result<(), ConfigError> {
        if let Some(i) = self.pinned.iter().position(|p| p.trim().is_empty()) {
            return Err(ConfigError(format!("pinned item {} is empty", i + 1)));
        }
        if !HEIGHT_RANGE.contains(&self.bar.height) {
            return Err(ConfigError(format!(
                "bar.height is {}; it must be between {} and {}",
                self.bar.height,
                HEIGHT_RANGE.start(),
                HEIGHT_RANGE.end()
            )));
        }
        if let Some(opacity) = self.bar.background.opacity
            && !(0.0..=1.0).contains(&opacity)
        {
            return Err(ConfigError(format!(
                "bar.background.opacity is {opacity}; it must be between 0 and 1"
            )));
        }
        if self.launcher.clipboard_history > MAX_CLIPBOARD_HISTORY {
            return Err(ConfigError(format!(
                "launcher.clipboard_history is {}; it must be at most {MAX_CLIPBOARD_HISTORY}",
                self.launcher.clipboard_history
            )));
        }
        let launcher = Hotkey::parse(&self.launcher.hotkey)
            .map_err(|e| ConfigError(format!("launcher.hotkey: {e}")))?;
        let mut taken = vec![launcher];
        for (i, shortcut) in self.shortcuts.iter().enumerate() {
            let n = i + 1;
            let keys = Hotkey::parse(&shortcut.keys)
                .map_err(|e| ConfigError(format!("shortcut {n}: {e}")))?;
            if taken.contains(&keys) {
                return Err(ConfigError(format!(
                    "shortcut {n}: {keys} is already used by the launcher or another shortcut"
                )));
            }
            taken.push(keys);
            if shortcut.run.trim().is_empty() {
                return Err(ConfigError(format!("shortcut {n} has nothing to run")));
            }
        }
        Ok(())
    }

    /// The launcher's shortcut. The config was checked, so it parses.
    pub fn launcher_hotkey(&self) -> Hotkey {
        Hotkey::parse(&self.launcher.hotkey)
            .or_else(|_| Hotkey::parse(DEFAULT_HOTKEY))
            .expect("the default parses")
    }

    /// The text of a new config file: the defaults, with a line that points editors at the schema.
    pub fn default_file() -> String {
        let body = serde_yaml_ng::to_string(&Self::default()).unwrap_or_default();
        format!(
            "# yaml-language-server: $schema=config.schema.json\n\
             # MenYou config. Every key: https://github.com/Rafita2840/menYou/blob/main/docs/CONFIG.md\n\
             # Changes apply as soon as you save.\n\n{body}"
        )
    }

    /// `text` (the file `old` was read from) rewritten to hold `self`: each
    /// top-level key whose value changed is written again, and the others keep
    /// their text and comments (T26).
    pub fn write_over(&self, text: &str, old: &Config) -> String {
        use serde_yaml_ng::{Mapping, Value};
        let map = |c: &Config| match serde_yaml_ng::to_value(c) {
            Ok(Value::Mapping(m)) => m,
            _ => Mapping::new(),
        };
        let (before, after) = (map(old), map(self));
        let mut out = text.to_owned();
        let keys: Vec<&Value> = after.keys().chain(before.keys()).collect();
        let mut done: Vec<&Value> = Vec::new();
        for key in keys {
            if done.contains(&key) {
                continue;
            }
            done.push(key);
            let Some(name) = key.as_str() else { continue };
            let new = after.get(key);
            if new == before.get(key) {
                continue;
            }
            let block = new.map(|v| {
                let mut one = Mapping::new();
                one.insert(key.clone(), v.clone());
                serde_yaml_ng::to_string(&one).unwrap_or_default()
            });
            out = crate::pins::set_block(&out, name, block.as_deref());
        }
        out
    }

    /// The JSON Schema of a theme file, for editors.
    pub fn theme_schema_json() -> String {
        let schema = schemars::schema_for!(crate::theme::Theme);
        serde_json::to_string_pretty(&schema).unwrap_or_default() + "\n"
    }

    /// The JSON Schema of the config file, for editors.
    pub fn schema_json() -> String {
        let schema = schemars::schema_for!(Config);
        serde_json::to_string_pretty(&schema).unwrap_or_default() + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_yaml("").unwrap(), Config::default());
    }

    #[test]
    fn partial_file_keeps_other_defaults() {
        let config = Config::from_yaml("bar:\n  position: top\n").unwrap();
        assert_eq!(config.bar.position, Edge::Top);
        assert_eq!(config.bar.height, 48);
        assert_eq!(config.bar.alignment, Alignment::Center);
    }

    #[test]
    fn unknown_key_is_an_error_that_names_it() {
        let error = Config::from_yaml("bar:\n  colour: red\n").unwrap_err();
        assert!(error.to_string().contains("colour"), "{error}");
    }

    #[test]
    fn error_names_the_line() {
        let error = Config::from_yaml("bar:\n  height: 48\n  position: sideways\n").unwrap_err();
        assert!(error.to_string().contains("line 3"), "{error}");
    }

    #[test]
    fn phase4_keys() {
        let config = Config::from_yaml(
            "start_with_windows: true\nbar:\n  scroll_desktops: false\nlauncher:\n  clipboard_history: 0\n  file_search: false\n",
        )
        .unwrap();
        assert!(config.start_with_windows);
        assert!(!config.bar.scroll_desktops);
        assert_eq!(config.launcher.clipboard_history, 0);
        assert!(!config.launcher.file_search);
        let defaults = Config::default();
        assert!(!defaults.start_with_windows);
        assert!(defaults.bar.scroll_desktops);
        assert_eq!(
            defaults.launcher.clipboard_history,
            DEFAULT_CLIPBOARD_HISTORY
        );
        assert!(Config::from_yaml("launcher:\n  clipboard_history: 500\n").is_err());
    }

    #[test]
    fn height_out_of_range_is_an_error() {
        assert!(Config::from_yaml("bar:\n  height: 4\n").is_err());
        assert!(Config::from_yaml("bar:\n  height: 500\n").is_err());
    }

    #[test]
    fn background_and_text() {
        use crate::look::{Direction, Rgb, Style};
        let config = Config::from_yaml(
            "bar:\n  text: dark\n  background:\n    style: gradient\n    color: '#FFFFFF'\n    gradient_to: '#0078d4'\n    direction: vertical\n    opacity: 0.5\n",
        )
        .unwrap();
        let b = &config.bar.background;
        assert_eq!(b.style, Style::Gradient);
        assert_eq!(
            (b.color, b.gradient_to),
            (Rgb(0xFFFFFF).into(), Rgb(0x0078D4).into())
        );
        assert_eq!(b.direction, Direction::Vertical);
        assert_eq!(b.opacity(), 0.5);
        assert_eq!(config.bar.text, Text::Dark);
        let partial = Config::from_yaml("bar:\n  background:\n    style: solid\n").unwrap();
        assert_eq!(
            partial.bar.background.color,
            crate::look::DEFAULT_COLOR.into()
        );
    }

    #[test]
    fn bad_background_is_an_error() {
        let colour = Config::from_yaml("bar:\n  background:\n    color: red\n").unwrap_err();
        assert!(colour.to_string().contains("#RRGGBB"), "{colour}");
        assert!(Config::from_yaml("bar:\n  background:\n    opacity: 2\n").is_err());
        assert!(Config::from_yaml("bar:\n  background:\n    style: wood\n").is_err());
    }

    #[test]
    fn terminal_command() {
        assert_eq!(Config::default().terminal, "");
        let config = Config::from_yaml("terminal: wezterm-gui.exe\n").unwrap();
        assert_eq!(config.terminal, "wezterm-gui.exe");
    }

    #[test]
    fn pinned_list() {
        let config = Config::from_yaml("pinned:\n  - 'C:\\x\\a.exe'\n  - App!Id\n").unwrap();
        assert_eq!(config.pinned, [r"C:\x\a.exe", "App!Id"]);
        assert!(Config::from_yaml("pinned: ['']\n").is_err());
    }

    #[test]
    fn launcher_and_shortcuts() {
        let config = Config::from_yaml(
            "launcher:\n  hotkey: win+shift+space\nshortcuts:\n  - keys: ctrl+alt+t\n    run: command:lock\nbar:\n  start_button: windows\n",
        )
        .unwrap();
        assert_eq!(config.launcher_hotkey().to_string(), "win+shift+space");
        assert_eq!(config.shortcuts[0].run, "command:lock");
        assert_eq!(config.bar.start_button, StartButton::Windows);
        assert_eq!(
            Config::default().launcher_hotkey().to_string(),
            DEFAULT_HOTKEY
        );
    }

    #[test]
    fn bad_or_clashing_shortcuts_are_errors() {
        let bad = Config::from_yaml("launcher:\n  hotkey: space\n").unwrap_err();
        assert!(bad.to_string().contains("launcher.hotkey"), "{bad}");
        let clash =
            Config::from_yaml("shortcuts:\n  - keys: Ctrl+Alt+Space\n    run: notepad.exe\n")
                .unwrap_err();
        assert!(clash.to_string().contains("already used"), "{clash}");
        assert!(Config::from_yaml("shortcuts:\n  - keys: ctrl+alt+n\n    run: ''\n").is_err());
        assert!(Config::from_yaml("shortcuts:\n  - keys: ctrl+alt+n\n").is_err());
    }

    #[test]
    fn default_file_parses_back_to_defaults() {
        assert_eq!(
            Config::from_yaml(&Config::default_file()).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn write_over_changes_only_what_changed() {
        let text = "# mine\nbar:\n  height: 40 # tall\nlauncher:\n  hotkey: ctrl+alt+k # keep\n";
        let old = Config::from_yaml(text).unwrap();
        let mut new = old.clone();
        new.terminal = "wezterm-gui.exe".into();
        new.pinned = vec!["a.exe".into()];
        let out = new.write_over(text, &old);
        assert!(out.starts_with(text), "{out}");
        assert_eq!(Config::from_yaml(&out).unwrap(), new);
        let mut taller = new.clone();
        taller.bar.height = 64;
        taller.terminal.clear();
        let out2 = taller.write_over(&out, &new);
        assert!(out2.contains("hotkey: ctrl+alt+k # keep"), "{out2}");
        assert!(!out2.contains("terminal"), "{out2}");
        assert_eq!(Config::from_yaml(&out2).unwrap(), taller);
        assert_eq!(old.write_over(text, &old), text);
    }

    #[test]
    fn new_file_leaves_the_look_to_themes() {
        let file = Config::default_file();
        for key in ["background", "text:", "accent", "theme"] {
            assert!(!file.contains(key), "{key} in\n{file}");
        }
    }

    #[test]
    fn schema_lists_the_keys() {
        let schema = Config::schema_json();
        for key in [
            "bar",
            "position",
            "height",
            "alignment",
            "bottom",
            "center",
            "pinned",
            "launcher",
            "hotkey",
            "shortcuts",
            "start_button",
            "background",
            "gradient_to",
            "transparent",
        ] {
            assert!(schema.contains(key), "{key} missing from schema");
        }
    }

    #[test]
    fn sections_export_and_import_alone() {
        let mut mine = Config::default();
        mine.bar.height = 40;
        mine.bar.accent = crate::look::Accent::Color(crate::look::Rgb(0xFF0000));
        mine.pinned = vec!["Chrome".into()];
        mine.shortcuts.push(Shortcut {
            keys: "ctrl+alt+t".into(),
            run: "command:terminal".into(),
        });
        let bar = mine.section_yaml(Section::Bar);
        assert!(bar.contains("height: 40"), "{bar}");
        assert!(!bar.contains("Chrome"), "{bar}");
        assert!(!bar.contains("accent"), "{bar}");
        assert!(!bar.contains("shortcuts"), "{bar}");

        // Into someone else's config: their look and shortcuts stay.
        let mut theirs = Config::default();
        theirs.bar.text = crate::look::Text::Dark;
        let imported = theirs.with_section(Section::Bar, &bar).unwrap();
        assert_eq!(imported.bar.height, 40);
        assert!(imported.pinned.is_empty());
        assert_eq!(imported.bar.text, crate::look::Text::Dark);
        assert_eq!(imported.bar.accent, crate::look::Accent::Windows);
        assert!(imported.shortcuts.is_empty());

        let keys = mine.section_yaml(Section::Shortcuts);
        let imported = theirs.with_section(Section::Shortcuts, &keys).unwrap();
        assert_eq!(imported.shortcuts, mine.shortcuts);
        assert_eq!(imported.bar.height, 48);

        let all = mine.section_yaml(Section::All);
        assert!(!all.contains("Chrome"), "{all}");
        theirs.pinned = vec!["Edge".into()];
        let imported = theirs.with_section(Section::All, &all).unwrap();
        assert_eq!(imported.pinned, ["Edge"]);
        assert_eq!(
            Config {
                pinned: mine.pinned.clone(),
                ..imported
            },
            mine
        );

        assert!(theirs.with_section(Section::Bar, &keys).is_err());
        assert!(
            theirs
                .with_section(Section::Bar, "bar:\n  height: 2\n")
                .is_err()
        );
    }
}
