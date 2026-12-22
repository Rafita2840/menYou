//! The settings window: pages for the bar, its look, pinned apps, shortcuts and
//! the quick terminal. It edits a copy of the config and writes only the
//! top-level keys that changed, so comments elsewhere in the file stay.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Color32, RichText};
use menyou_core::config::{
    Alignment, Config, DEFAULT_HOTKEY, Edge, HEIGHT_RANGE, MAX_CLIPBOARD_HISTORY, Section,
    Shortcut, StartButton, WindowCount,
};
use menyou_core::hotkey::Hotkey;
use menyou_core::look::{Accent, Background, Direction, GLASS_OPACITY, Paint, Rgb, Style, Text};
use menyou_core::theme::{BUILT_IN, Theme};

use crate::owner::Owner;

/// How often the file is checked for changes made elsewhere.
const POLL: Duration = Duration::from_secs(1);
/// The theme entry for your own look.
const CUSTOM: &str = "Custom";
const ERROR: Color32 = Color32::from_rgb(0xE8, 0x5C, 0x4A);

/// `--config <file>`, else `MENYOU_CONFIG`, else MenYou's default place (D8).
pub fn config_path(mut args: impl Iterator<Item = std::ffi::OsString>) -> PathBuf {
    while let Some(arg) = args.next() {
        if arg == "--config"
            && let Some(path) = args.next()
        {
            return PathBuf::from(path);
        }
    }
    std::env::var_os("MENYOU_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default();
            home.join(".config").join("menyou").join("config.yaml")
        })
}

pub fn run(path: PathBuf, owner: Option<Owner>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MenYou settings")
            .with_inner_size([960.0, 660.0])
            .with_min_inner_size([560.0, 400.0])
            // MenYou's own, rather than egui's.
            .with_icon(egui::IconData {
                rgba: include_bytes!("../../../assets/settings-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "MenYou settings",
        options,
        Box::new(|_| Ok(Box::new(Settings::open(path, owner)))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Bar,
    Look,
    Shortcuts,
    About,
}

const PAGES: &[(Page, &str)] = &[
    (Page::Bar, "Bar"),
    (Page::Look, "Look"),
    (Page::Shortcuts, "Launcher and shortcuts"),
    (Page::About, "About"),
];

struct Settings {
    path: PathBuf,
    /// The file as last read or written.
    text: String,
    /// What `text` holds, without its theme; `None` when the file has a mistake.
    saved: Option<Config>,
    /// The copy being edited.
    edit: Config,
    /// Why the file could not be read, or why the edit can't be saved.
    problem: Option<String>,
    /// The file changed on disk while there were unsaved edits.
    changed_outside: bool,
    modified: Option<SystemTime>,
    page: Page,
    new_pin: String,
    /// The keys box waiting for a key press, if any.
    recording: Option<Target>,
    /// The MenYou that opened the app; when it quits, the app closes too.
    owner: Option<Owner>,
    /// MenYou quit while there were unsaved edits, so the app stayed open.
    owner_gone: bool,
    /// The name typed for saving the look.
    look_name: String,
    /// What the last look action did, or why it failed.
    look_note: Option<(bool, String)>,
    /// What the last import or export did, or why it failed, and where.
    transfer_note: Option<(Section, bool, String)>,
}

/// Something done with saved looks, applied after the page is drawn.
enum LookAction {
    Save,
    Delete(String),
    Import,
    Export,
}

/// A keys box.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Launcher,
    Terminal,
    Shortcut(usize),
}

/// What runs the quick terminal.
const TERMINAL: &str = "command:terminal";

/// The keys of the shortcut that runs the quick terminal, or "".
fn terminal_keys(config: &Config) -> String {
    config
        .shortcuts
        .iter()
        .find(|s| s.run.trim() == TERMINAL)
        .map(|s| s.keys.clone())
        .unwrap_or_default()
}

/// Sets the quick terminal's keys: changes its shortcut, adds one, or removes it
/// when `keys` is empty.
fn set_terminal_keys(config: &mut Config, keys: String) {
    let at = config
        .shortcuts
        .iter()
        .position(|s| s.run.trim() == TERMINAL);
    match (at, keys.trim().is_empty()) {
        (Some(i), true) => {
            config.shortcuts.remove(i);
        }
        (Some(i), false) => config.shortcuts[i].keys = keys,
        (None, false) => config.shortcuts.push(Shortcut {
            keys,
            run: TERMINAL.to_owned(),
        }),
        (None, true) => {}
    }
}

/// The keys written as the config spells them, from a key press; `None` for a key
/// MenYou can't use.
fn keys_of(key: egui::Key, m: egui::Modifiers) -> Option<String> {
    use egui::Key as K;
    let name = match key {
        K::Comma => ",".to_owned(),
        K::Minus => "-".to_owned(),
        K::Period => ".".to_owned(),
        K::Slash => "/".to_owned(),
        K::Backtick => "`".to_owned(),
        K::OpenBracket => "[".to_owned(),
        K::Backslash => "\\".to_owned(),
        K::CloseBracket => "]".to_owned(),
        K::Quote => "'".to_owned(),
        K::Semicolon => ";".to_owned(),
        K::Equals => "=".to_owned(),
        other => other.name().to_ascii_lowercase(),
    };
    let mut keys = String::new();
    for (on, word) in [(m.ctrl, "ctrl+"), (m.alt, "alt+"), (m.shift, "shift+")] {
        if on {
            keys.push_str(word);
        }
    }
    keys.push_str(&name);
    Hotkey::parse(&keys).ok().map(|_| keys)
}

impl Settings {
    fn open(path: PathBuf, owner: Option<Owner>) -> Self {
        let mut s = Self {
            path,
            text: String::new(),
            saved: None,
            edit: Config::default(),
            problem: None,
            changed_outside: false,
            modified: None,
            page: Page::Bar,
            new_pin: String::new(),
            recording: None,
            owner,
            owner_gone: false,
            look_name: String::new(),
            look_note: None,
            transfer_note: None,
        };
        s.reload();
        s
    }

    fn modified_now(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
    }

    /// Reads the file again, dropping unsaved edits.
    fn reload(&mut self) {
        self.modified = self.modified_now();
        self.changed_outside = false;
        self.text = std::fs::read_to_string(&self.path).unwrap_or_default();
        match Config::from_yaml(&self.text) {
            Ok(config) => {
                self.edit = config.clone();
                self.saved = Some(config);
                self.problem = None;
            }
            Err(e) => {
                self.saved = None;
                self.problem = Some(format!(
                    "{} has a mistake, so nothing can be saved until it is fixed: {e}",
                    self.path.display()
                ));
            }
        }
    }

    fn dirty(&self) -> bool {
        self.saved.as_ref().is_some_and(|s| *s != self.edit)
    }

    fn themes_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).join("themes")
    }

    /// The file's new text, or why the edit is refused.
    fn candidate(&self) -> Result<String, String> {
        let saved = self.saved.as_ref().ok_or("the file has a mistake")?;
        let text = self.edit.write_over(&self.text, saved);
        let themes = self.themes_dir();
        Config::from_yaml_themed(&text, |name| {
            std::fs::read_to_string(themes.join(format!("{name}.yaml"))).ok()
        })
        .map(|_| text)
        .map_err(|e| e.to_string())
    }

    fn save(&mut self) {
        match self.candidate() {
            Ok(text) => {
                if let Some(dir) = self.path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                match std::fs::write(&self.path, &text) {
                    Ok(()) => {
                        self.text = text;
                        self.saved = Some(self.edit.clone());
                        self.modified = self.modified_now();
                        self.changed_outside = false;
                    }
                    Err(e) => self.problem = Some(format!("Could not save: {e}")),
                }
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Picks up changes made in the file while the app is open.
    fn poll(&mut self) {
        let now = self.modified_now();
        if now == self.modified {
            return;
        }
        if self.dirty() {
            self.changed_outside = true;
            self.modified = now;
        } else {
            self.reload();
        }
    }

    fn theme_names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILT_IN.iter().map(|(n, _)| (*n).to_owned()).collect();
        if let Ok(entries) = std::fs::read_dir(self.themes_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("yaml"))
                    && let Some(stem) = path.file_stem()
                {
                    names.push(stem.to_string_lossy().into_owned());
                }
            }
        }
        names
    }
}

impl eframe::App for Settings {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        if self.owner.as_ref().is_some_and(Owner::gone) {
            self.owner = None;
            self.owner_gone = true;
        }
        if self.owner_gone && !self.dirty() {
            // MenYou quit; nothing is left to save, so close with it.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint_after(POLL);
        self.record(ui.ctx());
        egui::Panel::left("pages")
            .resizable(false)
            .exact_size(190.0)
            .show(ui, |ui| {
                ui.add_space(12.0);
                ui.heading("MenYou");
                ui.add_space(8.0);
                for &(page, name) in PAGES {
                    ui.selectable_value(&mut self.page, page, name);
                }
            });
        egui::Panel::bottom("actions").show(ui, |ui| {
            ui.add_space(6.0);
            self.actions(ui);
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.add_enabled_ui(self.saved.is_some(), |ui| match self.page {
                    Page::Bar => self.bar_page(ui),
                    Page::Look => self.look_page(ui),
                    Page::Shortcuts => self.shortcuts_page(ui),
                    Page::About => self.about_page(ui),
                });
            });
        });
    }
}

impl Settings {
    /// While a keys box records, the next key press (with its modifiers) fills it.
    fn record(&mut self, ctx: &egui::Context) {
        let Some(target) = self.recording else { return };
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else {
            return;
        };
        self.recording = None;
        if key == egui::Key::Escape {
            return;
        }
        let Some(keys) = keys_of(key, modifiers) else {
            // A key alone, such as a letter: keep waiting for one with a modifier.
            self.recording = Some(target);
            return;
        };
        match target {
            Target::Launcher => self.edit.launcher.hotkey = keys,
            Target::Terminal => set_terminal_keys(&mut self.edit, keys),
            Target::Shortcut(i) => {
                if let Some(s) = self.edit.shortcuts.get_mut(i) {
                    s.keys = keys;
                }
            }
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui) {
        let candidate = if self.dirty() {
            Some(self.candidate())
        } else {
            None
        };
        if let Some(problem) = &self.problem
            && self.saved.is_none()
        {
            ui.colored_label(ERROR, problem);
        }
        if let Some(Err(e)) = &candidate {
            ui.colored_label(ERROR, e);
        }
        if self.owner_gone {
            ui.colored_label(
                ERROR,
                "MenYou has quit. Save or undo your changes and this window closes too.",
            );
        }
        if self.changed_outside {
            ui.colored_label(
                ERROR,
                "The file changed outside the app. Reload to see it, or save to keep your edits.",
            );
        }
        ui.horizontal(|ui| {
            let can_save = matches!(candidate, Some(Ok(_)));
            if ui
                .add_enabled(can_save, egui::Button::new("Save"))
                .clicked()
            {
                self.save();
            }
            if ui
                .add_enabled(
                    self.dirty() || self.changed_outside,
                    egui::Button::new("Undo changes"),
                )
                .clicked()
            {
                self.reload();
            }
            ui.separator();
            self.transfer_buttons(ui, Section::All);
            ui.separator();
            if self.dirty() {
                ui.weak("Unsaved changes");
            } else if self.saved.is_some() {
                ui.weak("Saved. MenYou applies changes as soon as they are saved.");
            } else if ui.button("Reload").clicked() {
                self.reload();
            }
        });
    }

    fn bar_page(&mut self, ui: &mut egui::Ui) {
        let Config {
            bar,
            start_with_windows,
            ..
        } = &mut self.edit;
        ui.heading("Bar");
        ui.add_space(8.0);
        egui::Grid::new("bar")
            .num_columns(2)
            .spacing([24.0, 12.0])
            .show(ui, |ui| {
                ui.label("Position");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut bar.position, Edge::Bottom, "Bottom");
                    ui.radio_value(&mut bar.position, Edge::Top, "Top");
                });
                ui.end_row();
                ui.label("Height");
                ui.add(egui::Slider::new(&mut bar.height, HEIGHT_RANGE).suffix(" px"));
                ui.end_row();
                ui.label("Apps");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut bar.alignment, Alignment::Center, "Centred");
                    ui.radio_value(&mut bar.alignment, Alignment::Left, "Left");
                });
                ui.end_row();
                ui.label("Start button opens");
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut bar.start_button,
                        StartButton::Launcher,
                        "MenYou's launcher",
                    );
                    ui.radio_value(
                        &mut bar.start_button,
                        StartButton::Windows,
                        "Windows' Start menu",
                    );
                });
                ui.end_row();
                ui.label("Several windows");
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut bar.window_count,
                        WindowCount::Stack,
                        "Stacked, like Windows",
                    )
                    .on_hover_text("A second plate behind the highlighted button");
                    ui.radio_value(&mut bar.window_count, WindowCount::Number, "Number")
                        .on_hover_text("A badge with the number of windows");
                    ui.radio_value(&mut bar.window_count, WindowCount::Off, "Off");
                });
                ui.end_row();
                ui.label("Minimize animation");
                ui.checkbox(
                    &mut bar.minimize_animation,
                    "Animate windows as they minimize and restore",
                )
                .on_hover_text(
                    "Windows aims it at its own hidden taskbar, so it plays towards the \
                     centre of the screen. Off turns it off while MenYou runs.",
                );
                ui.end_row();
                ui.label("Mouse wheel");
                ui.checkbox(
                    &mut bar.scroll_desktops,
                    "Scroll on the bar to switch virtual desktops",
                )
                .on_hover_text("Down for the next desktop, up for the previous one");
                ui.end_row();
                ui.label("Startup");
                ui.checkbox(start_with_windows, "Start MenYou with Windows")
                    .on_hover_text("Starts MenYou when you sign in, for this Windows user only");
                ui.end_row();
            });
        ui.add_space(8.0);
        ui.weak("Height is at 100% scaling; MenYou scales it with each monitor.");
        ui.add_space(12.0);
        egui::CollapsingHeader::new("Pinned apps")
            .default_open(false)
            .show(ui, |ui| self.pinned_section(ui));
        ui.add_space(12.0);
        self.transfer_buttons(ui, Section::Bar);
    }

    /// The look the bar shows now: the theme's, with the config's own keys over it.
    fn shown_look(&self) -> (Background, Text, Accent) {
        let own = |c: &Config| (c.bar.background.clone(), c.bar.text, c.bar.accent);
        if self.edit.theme.is_empty() {
            return own(&self.edit);
        }
        let Some(saved) = self.saved.as_ref() else {
            return own(&self.edit);
        };
        let text = self.edit.write_over(&self.text, saved);
        let themes = self.themes_dir();
        Config::from_yaml_themed(&text, |name| {
            std::fs::read_to_string(themes.join(format!("{name}.yaml"))).ok()
        })
        .map(|c| own(&c))
        .unwrap_or_else(|_| own(&self.edit))
    }

    /// Import and Export buttons for a section of the config, and what the last
    /// one did.
    fn transfer_buttons(&mut self, ui: &mut egui::Ui, section: Section) {
        let (what, file) = match section {
            Section::Bar => ("the bar settings", "menyou-bar.yaml"),
            Section::Shortcuts => (
                "the launcher keys, shortcuts and terminal",
                "menyou-shortcuts.yaml",
            ),
            Section::All => ("every setting but the pinned apps", "menyou-config.yaml"),
        };
        let (import, export) = if section == Section::All {
            ("Import all…", "Export all…")
        } else {
            ("Import…", "Export…")
        };
        ui.horizontal(|ui| {
            let can = self.saved.is_some();
            if ui
                .add_enabled(can, egui::Button::new(import))
                .on_hover_text(format!("Replaces {what} with a file's"))
                .clicked()
            {
                let note = self.import_section(section);
                self.transfer_note = note.map(|(ok, text)| (section, ok, text));
            }
            if ui
                .button(export)
                .on_hover_text(format!("Saves {what} to a file you can share or keep"))
                .clicked()
            {
                let note = self.export_section(section, file);
                self.transfer_note = note.map(|(ok, text)| (section, ok, text));
            }
            if let Some((at, ok, note)) = &self.transfer_note
                && *at == section
            {
                if *ok {
                    ui.weak(note);
                } else {
                    ui.colored_label(ERROR, note);
                }
            }
        });
    }

    fn export_section(&self, section: Section, file: &str) -> Option<(bool, String)> {
        let path = rfd::FileDialog::new()
            .set_title("Export")
            .set_file_name(file)
            .add_filter("MenYou settings", &["yaml"])
            .save_file()?;
        let text = format!(
            "# MenYou settings, exported from the settings app. Import them there.\n{}",
            self.edit.section_yaml(section)
        );
        Some(match std::fs::write(&path, text) {
            Ok(()) => (true, format!("Exported to {}.", path.display())),
            Err(e) => (false, format!("Could not export: {e}")),
        })
    }

    fn import_section(&mut self, section: Section) -> Option<(bool, String)> {
        let path = rfd::FileDialog::new()
            .set_title("Import")
            .add_filter("MenYou settings", &["yaml", "yml"])
            .pick_file()?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => return Some((false, format!("Could not read it: {e}"))),
        };
        Some(match self.edit.with_section(section, &text) {
            Ok(config) => {
                self.edit = config;
                (true, "Imported. Save below to apply it.".into())
            }
            Err(e) => (false, format!("Could not import it: {e}")),
        })
    }

    /// Does a saved-look action on the look shown; returns the theme to pick after.
    fn look_action(
        &mut self,
        action: LookAction,
        shown: &(Background, Text, Accent),
    ) -> Option<String> {
        let result = match action {
            LookAction::Save => {
                let name = self.look_name.trim().to_owned();
                self.write_look(&name, &look_text(shown)).map(|()| {
                    self.look_name.clear();
                    (
                        Some(name.clone()),
                        format!("Saved as \"{name}\". Save below to keep it picked."),
                    )
                })
            }
            LookAction::Delete(name) => {
                std::fs::remove_file(self.themes_dir().join(format!("{name}.yaml")))
                    .map(|()| (Some(String::new()), format!("Deleted \"{name}\".")))
                    .map_err(|e| format!("Could not delete \"{name}\": {e}"))
            }
            LookAction::Import => self.import_look(),
            LookAction::Export => {
                let name = if self.edit.theme.is_empty() {
                    "my look".to_owned()
                } else {
                    self.edit.theme.clone()
                };
                let path = rfd::FileDialog::new()
                    .set_title("Export this look")
                    .set_file_name(format!("{name}.yaml"))
                    .add_filter("MenYou look", &["yaml"])
                    .save_file()?;
                std::fs::write(&path, look_text(shown))
                    .map(|()| (None, format!("Exported to {}.", path.display())))
                    .map_err(|e| format!("Could not export: {e}"))
            }
        };
        match result {
            Ok((pick, note)) => {
                // Nothing to say when a dialog was cancelled.
                if !note.is_empty() {
                    self.look_note = Some((true, note));
                }
                pick
            }
            Err(e) => {
                self.look_note = Some((false, e));
                None
            }
        }
    }

    /// Copies a look file someone shared into the themes folder, under a name of
    /// its own, and picks it.
    fn import_look(&mut self) -> Result<(Option<String>, String), String> {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import a look")
            .add_filter("MenYou look", &["yaml", "yml"])
            .pick_file()
        else {
            return Ok((None, String::new()));
        };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not read it: {e}"))?;
        serde_yaml_ng::from_str::<Theme>(&text)
            .map_err(|e| format!("That file is not a MenYou look: {e}"))?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "imported".into());
        let base = clean_name(&stem);
        let taken = self.theme_names();
        let name = (1..)
            .map(|i| {
                if i == 1 {
                    base.clone()
                } else {
                    format!("{base} {i}")
                }
            })
            .find(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n)))
            .unwrap_or(base);
        self.write_look(&name, &text)?;
        Ok((
            Some(name.clone()),
            format!("Imported as \"{name}\". Save below to keep it picked."),
        ))
    }

    /// Writes `themes/<name>.yaml`, refusing the built-in names.
    fn write_look(&self, name: &str, text: &str) -> Result<(), String> {
        if name != clean_name(name) {
            return Err("Use letters, numbers, spaces, - and _ for the name.".into());
        }
        if BUILT_IN.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(format!(
                "\"{name}\" is a built-in theme; pick another name."
            ));
        }
        let dir = self.themes_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save: {e}"))?;
        std::fs::write(dir.join(format!("{name}.yaml")), text)
            .map_err(|e| format!("Could not save: {e}"))
    }

    fn look_page(&mut self, ui: &mut egui::Ui) {
        let themes = self.theme_names();
        let shown = self.shown_look();
        let (mut b, mut text, mut accent) = shown.clone();
        ui.heading("Look");
        ui.add_space(8.0);
        let mut picked: Option<String> = None;
        let mut action: Option<LookAction> = None;
        egui::Grid::new("look")
            .num_columns(2)
            .spacing([24.0, 12.0])
            .show(ui, |ui| {
                ui.label("Theme");
                let current = if self.edit.theme.is_empty() {
                    CUSTOM.to_owned()
                } else {
                    self.edit.theme.clone()
                };
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(current.clone())
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.edit.theme.is_empty(), CUSTOM)
                            .clicked()
                        {
                            picked = Some(String::new());
                        }
                        for name in &themes {
                            if ui
                                .selectable_label(self.edit.theme == *name, name.as_str())
                                .clicked()
                            {
                                picked = Some(name.clone());
                            }
                        }
                    });
                ui.end_row();

                ui.label("Saved looks");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.look_name)
                            .desired_width(140.0)
                            .hint_text("Name"),
                    );
                    let named = !self.look_name.trim().is_empty();
                    if ui
                        .add_enabled(named, egui::Button::new("Save this look"))
                        .on_hover_text("Saves the background, text and accent as a theme you can pick above")
                        .clicked()
                    {
                        action = Some(LookAction::Save);
                    }
                    let own = !self.edit.theme.is_empty()
                        && !BUILT_IN.iter().any(|(n, _)| n.eq_ignore_ascii_case(&self.edit.theme));
                    if ui
                        .add_enabled(own, egui::Button::new("Delete"))
                        .on_hover_text("Deletes the saved look picked above")
                        .clicked()
                    {
                        action = Some(LookAction::Delete(self.edit.theme.clone()));
                    }
                    ui.separator();
                    if ui
                        .button("Import…")
                        .on_hover_text("Adds a look from a .yaml file someone shared")
                        .clicked()
                    {
                        action = Some(LookAction::Import);
                    }
                    if ui
                        .button("Export…")
                        .on_hover_text("Saves this look to a .yaml file you can share")
                        .clicked()
                    {
                        action = Some(LookAction::Export);
                    }
                });
                ui.end_row();
                if let Some((ok, note)) = &self.look_note {
                    ui.label("");
                    if *ok {
                        ui.weak(note);
                    } else {
                        ui.colored_label(ERROR, note);
                    }
                    ui.end_row();
                }

                ui.label("Background");
                egui::ComboBox::from_id_salt("style")
                    .selected_text(style_name(b.style))
                    .show_ui(ui, |ui| {
                        for style in [
                            Style::Glass,
                            Style::Solid,
                            Style::Gradient,
                            Style::Transparent,
                        ] {
                            ui.selectable_value(&mut b.style, style, style_name(style));
                        }
                    });
                ui.end_row();
                if b.style != Style::Transparent {
                    ui.label(if b.style == Style::Gradient {
                        "From"
                    } else {
                        "Colour"
                    });
                    let gradient = b.style == Style::Gradient;
                    let last = b.gradient_stops.len() + 1;
                    // Moves between colours, applied after the rows are drawn.
                    let mut swap: Option<(usize, usize)> = None;
                    let mut arrows = |ui: &mut egui::Ui, i: usize| {
                        if !gradient {
                            return;
                        }
                        let up = ui.add_enabled(i > 0, egui::Button::new("⏶").small());
                        if up.on_hover_text("Swap with the colour before").clicked() {
                            swap = Some((i, i - 1));
                        }
                        let down = ui.add_enabled(i < last, egui::Button::new("⏷").small());
                        if down.on_hover_text("Swap with the colour after").clicked() {
                            swap = Some((i, i + 1));
                        }
                    };
                    ui.horizontal(|ui| {
                        paint_edit(ui, "color", &mut b.color);
                        arrows(ui, 0);
                    });
                    ui.end_row();
                    if gradient {
                        let at: Vec<f32> =
                            (0..b.gradient_stops.len()).map(|i| b.stop_at(i)).collect();
                        let mut remove = None;
                        for (i, stop) in b.gradient_stops.iter_mut().enumerate() {
                            ui.label("Then");
                            ui.horizontal(|ui| {
                                paint_edit(ui, ("stop", i), &mut stop.color);
                                let mut place = at[i];
                                let slider = ui
                                    .add(
                                        egui::Slider::new(&mut place, 0.0..=1.0)
                                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                                            .custom_parser(|t| {
                                                t.trim().trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0)
                                            }),
                                    )
                                    .on_hover_text("Where this colour sits, from the start (0%) to the end (100%)");
                                if slider.changed() {
                                    stop.at = Some(place);
                                }
                                arrows(ui, i + 1);
                                if ui.small_button("Remove").clicked() {
                                    remove = Some(i);
                                }
                            });
                            ui.end_row();
                        }
                        if let Some(i) = remove {
                            b.gradient_stops.remove(i);
                        }
                        ui.label("To");
                        ui.horizontal(|ui| {
                            paint_edit(ui, "to", &mut b.gradient_to);
                            arrows(ui, last);
                        });
                        ui.end_row();
                        ui.label("");
                        ui.horizontal(|ui| {
                            if ui.button("+ Add a colour").clicked() {
                                // Before the last colour, starting as it.
                                b.gradient_stops.push(b.gradient_to.into());
                            }
                            let placed = b.gradient_stops.iter().any(|s| s.at.is_some());
                            if ui
                                .add_enabled(placed, egui::Button::new("Space evenly"))
                                .clicked()
                            {
                                for stop in &mut b.gradient_stops {
                                    stop.at = None;
                                }
                            }
                        });
                        ui.end_row();
                    }
                    if let Some((x, y)) = swap {
                        b.swap_colors(x, y);
                    }
                    if gradient {
                        ui.label("Direction");
                        ui.horizontal(|ui| {
                            ui.radio_value(
                                &mut b.direction,
                                Direction::Horizontal,
                                "Left to right",
                            );
                            ui.radio_value(&mut b.direction, Direction::Vertical, "Top to bottom");
                        });
                        ui.end_row();
                    }
                    ui.label("Opacity");
                    ui.horizontal(|ui| {
                        let mut own = b.opacity.is_some();
                        if ui.checkbox(&mut own, "Set").changed() {
                            b.opacity = own.then(|| b.opacity());
                        }
                        match &mut b.opacity {
                            Some(value) => {
                                ui.add(egui::Slider::new(value, 0.0..=1.0));
                            }
                            None => {
                                let default = if b.style == Style::Glass {
                                    GLASS_OPACITY
                                } else {
                                    1.0
                                };
                                ui.weak(format!("Style default ({default})"));
                            }
                        }
                    });
                    ui.end_row();
                }
                ui.label("Text");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut text, Text::Auto, "Automatic");
                    ui.radio_value(&mut text, Text::Light, "Light");
                    ui.radio_value(&mut text, Text::Dark, "Dark");
                });
                ui.end_row();
                ui.label("Accent");
                paint_edit(ui, "accent", &mut accent);
                ui.end_row();
            });
        if let Some(action) = action
            && let Some(name) = self.look_action(action, &shown)
        {
            picked = Some(name);
        }
        if let Some(name) = picked {
            // A theme sets the whole look, so the config's own look keys go.
            if name.is_empty() {
                // Custom starts from the look that showed.
                (
                    self.edit.bar.background,
                    self.edit.bar.text,
                    self.edit.bar.accent,
                ) = shown;
            } else {
                self.edit.bar.background = Background::default();
                self.edit.bar.text = Text::Auto;
                self.edit.bar.accent = Accent::Windows;
            }
            self.edit.theme = name;
        } else if (b.clone(), text, accent) != shown {
            // Changing anything makes the look your own, starting from what showed.
            self.edit.theme.clear();
            self.edit.bar.background = b;
            self.edit.bar.text = text;
            self.edit.bar.accent = accent;
        }
        ui.add_space(8.0);
        ui.weak(
            "A theme sets the background, text and accent: glass is Windows' dark glass, \
             solid is your Windows accent colour, light is white glass and oled is black. \
             Changing anything here switches to Custom, starting from what the theme showed. \
             Saved looks are theme files in the themes folder next to the config; export one \
             to share it, and import one someone shared.",
        );
    }

    fn pinned_section(&mut self, ui: &mut egui::Ui) {
        ui.weak("Kept on the bar in this order. Right-click an app on the bar to pin or unpin it there too.");
        ui.add_space(8.0);
        let pinned = &mut self.edit.pinned;
        let mut action: Option<(usize, i32)> = None;
        egui::Grid::new("pinned")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                let n = pinned.len();
                for (i, entry) in pinned.iter().enumerate() {
                    ui.label(entry.as_str());
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(i > 0, egui::Button::new("Up").small())
                            .clicked()
                        {
                            action = Some((i, -1));
                        }
                        if ui
                            .add_enabled(i + 1 < n, egui::Button::new("Down").small())
                            .clicked()
                        {
                            action = Some((i, 1));
                        }
                        if ui.small_button("Remove").clicked() {
                            action = Some((i, 0));
                        }
                    });
                    ui.end_row();
                }
            });
        match action {
            Some((i, 0)) => {
                pinned.remove(i);
            }
            Some((i, d)) => pinned.swap(i, (i as i32 + d) as usize),
            None => {}
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_pin)
                    .hint_text("AppUserModelID or path of a program or shortcut")
                    .desired_width(380.0),
            );
            let entry = self.new_pin.trim().to_owned();
            if ui
                .add_enabled(!entry.is_empty(), egui::Button::new("Pin"))
                .clicked()
            {
                pinned.push(entry);
                self.new_pin.clear();
            }
        });
        ui.weak("Tip: in the launcher, Ctrl+Shift+C copies an app's ID.");
    }

    fn shortcuts_page(&mut self, ui: &mut egui::Ui) {
        let Self {
            edit: config,
            recording,
            ..
        } = self;
        ui.heading("Launcher and shortcuts");
        ui.add_space(8.0);
        egui::Grid::new("launcher")
            .num_columns(2)
            .spacing([24.0, 12.0])
            .show(ui, |ui| {
                ui.label("Launcher keys");
                keys_edit(
                    ui,
                    &mut config.launcher.hotkey,
                    DEFAULT_HOTKEY,
                    Target::Launcher,
                    recording,
                );
                ui.end_row();
                ui.label("Quick terminal keys");
                let mut keys = terminal_keys(config);
                let before = keys.clone();
                keys_edit(ui, &mut keys, "none", Target::Terminal, recording);
                if keys != before {
                    set_terminal_keys(config, keys);
                }
                ui.end_row();
                ui.label("Clipboard history");
                ui.add(
                    egui::Slider::new(
                        &mut config.launcher.clipboard_history,
                        0..=MAX_CLIPBOARD_HISTORY,
                    )
                    .suffix(" texts"),
                )
                .on_hover_text(
                    "Copied texts the launcher keeps in memory, never on disk. 0 turns it off.",
                );
                ui.end_row();
                ui.label("File search");
                ui.checkbox(
                    &mut config.launcher.file_search,
                    "Find files and folders in your user folder",
                )
                .on_hover_text("Uses the Windows Search index");
                ui.end_row();
                ui.label("Quick terminal program");
                ui.add_sized(
                    [360.0, 22.0],
                    egui::TextEdit::singleline(&mut config.terminal)
                        .hint_text("Windows Terminal, else PowerShell"),
                );
                ui.end_row();
            });
        ui.weak(
            "The quick terminal keys bring the terminal to the front, start it, or minimize it. \
             The program can be wt.exe, powershell.exe, or a path such as \
             \"C:\\Program Files\\WezTerm\\wezterm-gui.exe\".",
        );
        ui.add_space(16.0);
        ui.label(RichText::new("Shortcuts").strong());
        ui.add_space(4.0);
        let mut remove = None;
        egui::Grid::new("shortcuts")
            .num_columns(3)
            .striped(true)
            .min_col_width(60.0)
            .show(ui, |ui| {
                ui.weak("Keys");
                ui.weak("Opens");
                ui.end_row();
                for (i, shortcut) in config.shortcuts.iter_mut().enumerate() {
                    keys_edit(
                        ui,
                        &mut shortcut.keys,
                        "ctrl+alt+t",
                        Target::Shortcut(i),
                        recording,
                    );
                    ui.add_sized(
                        [320.0, 22.0],
                        egui::TextEdit::singleline(&mut shortcut.run)
                            .hint_text("app ID, path, URI, command:lock, script:name"),
                    );
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = remove {
            config.shortcuts.remove(i);
            *recording = None;
        }
        if ui.button("Add a shortcut").clicked() {
            config.shortcuts.push(Shortcut {
                keys: String::new(),
                run: String::new(),
            });
        }
        ui.add_space(4.0);
        ui.weak(
            "Record, then press the keys. The Windows key can't be recorded: type win+ yourself. \
             Keys MenYou already uses (such as the launcher's) don't reach this window. \
             In the launcher, Ctrl+Shift+C copies what a result opens.",
        );
        ui.add_space(12.0);
        self.transfer_buttons(ui, Section::Shortcuts);
    }

    fn about_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("About MenYou");
        ui.add_space(8.0);
        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
        ui.hyperlink("https://github.com/Rafita2840/menYou");
        ui.add_space(12.0);
        ui.label(format!("Config: {}", self.path.display()));
        ui.horizontal(|ui| {
            if ui.button("Show the config file").clicked() {
                open_in_explorer(&self.path, true);
            }
            if ui.button("Open the logs folder").clicked()
                && let Some(local) = std::env::var_os("LOCALAPPDATA")
            {
                open_in_explorer(&PathBuf::from(local).join("menyou").join("logs"), false);
            }
        });
    }
}

fn style_name(style: Style) -> &'static str {
    match style {
        Style::Glass => "Glass",
        Style::Solid => "Solid colour",
        Style::Gradient => "Gradient",
        Style::Transparent => "Transparent",
    }
}

/// A look as a theme file.
fn look_text((background, text, accent): &(Background, Text, Accent)) -> String {
    let theme = Theme {
        background: Some(background.clone()),
        text: Some(*text),
        accent: Some(*accent),
    };
    let body = serde_yaml_ng::to_string(&theme).unwrap_or_default();
    format!(
        "# yaml-language-server: $schema=../theme.schema.json\n# A MenYou look: put it in the themes folder next to config.yaml.\n{body}"
    )
}

/// A file name turned into a theme name: letters, numbers, spaces, - and _.
fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "imported".into()
    } else {
        cleaned.to_owned()
    }
}

/// A colour that can follow Windows' accent: a checkbox, and a picker when it doesn't.
fn paint_edit(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, paint: &mut Paint) {
    ui.horizontal(|ui| {
        let mut follow = *paint == Paint::Windows;
        if ui.checkbox(&mut follow, "Windows' accent").changed() {
            *paint = if follow {
                Paint::Windows
            } else {
                Paint::Color(Rgb(0x0078D4))
            };
        }
        if let Paint::Color(rgb) = paint {
            color_edit(ui, rgb);
            hex_edit(ui, salt, rgb);
        }
    });
}

/// The colour as #RRGGBB text, to copy or paste one.
fn hex_edit(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, rgb: &mut Rgb) {
    let id = egui::Id::unique(("hex", salt));
    // While typing, the text is kept as typed; otherwise it shows the colour.
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| String::from(*rgb));
    let response = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(72.0)
            .hint_text("#RRGGBB"),
    );
    if response.changed() {
        let hex = text.trim().trim_start_matches('#');
        if let Ok(color) = Rgb::try_from(format!("#{hex}")) {
            *rgb = color;
        }
    }
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    response.on_hover_text("Type or paste a colour, such as #FF7E5F");
}

fn color_edit(ui: &mut egui::Ui, rgb: &mut Rgb) {
    let mut c = [(rgb.0 >> 16) as u8, (rgb.0 >> 8) as u8, rgb.0 as u8];
    if ui.color_edit_button_srgb(&mut c).changed() {
        rgb.0 = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
    }
}

/// A text box for keys with a Record button, and the reason under it when the
/// keys don't parse.
fn keys_edit(
    ui: &mut egui::Ui,
    keys: &mut String,
    hint: &str,
    target: Target,
    recording: &mut Option<Target>,
) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if *recording == Some(target) {
                ui.add_sized(
                    [170.0, 22.0],
                    egui::Label::new(RichText::new("Press the keys…").italics()),
                );
                if ui.small_button("Cancel").clicked() {
                    *recording = None;
                }
            } else {
                ui.add_sized(
                    [170.0, 22.0],
                    egui::TextEdit::singleline(keys).hint_text(hint.to_owned()),
                );
                if ui.small_button("Record").clicked() {
                    *recording = Some(target);
                }
            }
        });
        if !keys.trim().is_empty()
            && let Err(e) = Hotkey::parse(keys)
        {
            ui.colored_label(ERROR, e.to_string());
        }
    });
}

fn open_in_explorer(path: &Path, select: bool) {
    let mut command = std::process::Command::new("explorer.exe");
    if select {
        command.arg(format!("/select,{}", path.display()));
    } else {
        command.arg(path);
    }
    if let Err(e) = command.spawn() {
        eprintln!("could not open {}: {e}", path.display());
    }
}
