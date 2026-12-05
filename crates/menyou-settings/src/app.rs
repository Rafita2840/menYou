//! The settings window: pages for the bar, its look, pinned apps, shortcuts and
//! the quick terminal. It edits a copy of the config and writes only the
//! top-level keys that changed, so comments elsewhere in the file stay.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Color32, RichText};
use menyou_core::config::{
    Alignment, Config, DEFAULT_HOTKEY, Edge, HEIGHT_RANGE, Shortcut, StartButton,
};
use menyou_core::hotkey::Hotkey;
use menyou_core::look::{Accent, Direction, GLASS_OPACITY, Rgb, Style, Text};
use menyou_core::theme::BUILT_IN;

/// How often the file is checked for changes made elsewhere.
const POLL: Duration = Duration::from_secs(1);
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

pub fn run(path: PathBuf) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MenYou settings")
            .with_inner_size([760.0, 560.0])
            .with_min_inner_size([560.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MenYou settings",
        options,
        Box::new(|_| Ok(Box::new(Settings::open(path)))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Bar,
    Look,
    Pinned,
    Shortcuts,
    About,
}

const PAGES: &[(Page, &str)] = &[
    (Page::Bar, "Bar"),
    (Page::Look, "Look"),
    (Page::Pinned, "Pinned apps"),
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
}

impl Settings {
    fn open(path: PathBuf) -> Self {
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
        ui.ctx().request_repaint_after(POLL);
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
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_enabled_ui(self.saved.is_some(), |ui| match self.page {
                    Page::Bar => self.bar_page(ui),
                    Page::Look => self.look_page(ui),
                    Page::Pinned => self.pinned_page(ui),
                    Page::Shortcuts => self.shortcuts_page(ui),
                    Page::About => self.about_page(ui),
                });
            });
        });
    }
}

impl Settings {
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
        let bar = &mut self.edit.bar;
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
            });
        ui.add_space(8.0);
        ui.weak("Height is at 100% scaling; MenYou scales it with each monitor.");
    }

    fn look_page(&mut self, ui: &mut egui::Ui) {
        let themes = self.theme_names();
        let config = &mut self.edit;
        ui.heading("Look");
        ui.add_space(8.0);
        egui::Grid::new("look")
            .num_columns(2)
            .spacing([24.0, 12.0])
            .show(ui, |ui| {
                ui.label("Theme");
                let shown = if config.theme.is_empty() {
                    "None"
                } else {
                    config.theme.as_str()
                };
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(shown.to_owned())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut config.theme, String::new(), "None");
                        for name in &themes {
                            ui.selectable_value(&mut config.theme, name.clone(), name.as_str());
                        }
                    });
                ui.end_row();

                let b = &mut config.bar.background;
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
                    color_edit(ui, &mut b.color);
                    ui.end_row();
                    if b.style == Style::Gradient {
                        ui.label("To");
                        color_edit(ui, &mut b.gradient_to);
                        ui.end_row();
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
                    ui.radio_value(&mut config.bar.text, Text::Auto, "Automatic");
                    ui.radio_value(&mut config.bar.text, Text::Light, "Light");
                    ui.radio_value(&mut config.bar.text, Text::Dark, "Dark");
                });
                ui.end_row();
                ui.label("Accent");
                ui.horizontal(|ui| {
                    let mut follow = config.bar.accent == Accent::Windows;
                    if ui.checkbox(&mut follow, "Windows' accent colour").changed() {
                        config.bar.accent = if follow {
                            Accent::Windows
                        } else {
                            Accent::Color(Rgb(0x0078D4))
                        };
                    }
                    if let Accent::Color(rgb) = &mut config.bar.accent {
                        color_edit(ui, rgb);
                    }
                });
                ui.end_row();
            });
        ui.add_space(8.0);
        ui.weak(
            "A theme sets the background, text and accent. What you set here wins over it. \
             Your own themes go in the themes folder next to the config.",
        );
    }

    fn pinned_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("Pinned apps");
        ui.add_space(4.0);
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
        let config = &mut self.edit;
        ui.heading("Launcher and shortcuts");
        ui.add_space(8.0);
        egui::Grid::new("launcher")
            .num_columns(2)
            .spacing([24.0, 12.0])
            .show(ui, |ui| {
                ui.label("Launcher keys");
                keys_edit(ui, &mut config.launcher.hotkey, DEFAULT_HOTKEY);
                ui.end_row();
                ui.label("Quick terminal");
                ui.add(
                    egui::TextEdit::singleline(&mut config.terminal)
                        .hint_text("Windows Terminal, else PowerShell")
                        .desired_width(320.0),
                );
                ui.end_row();
            });
        ui.weak("Give the quick terminal keys with a shortcut that runs command:terminal.");
        ui.add_space(16.0);
        ui.label(RichText::new("Shortcuts").strong());
        ui.add_space(4.0);
        let mut remove = None;
        egui::Grid::new("shortcuts")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                ui.weak("Keys");
                ui.weak("Opens");
                ui.end_row();
                for (i, shortcut) in config.shortcuts.iter_mut().enumerate() {
                    keys_edit(ui, &mut shortcut.keys, "ctrl+alt+t");
                    ui.add(
                        egui::TextEdit::singleline(&mut shortcut.run)
                            .hint_text("app ID, path, URI, command:lock, script:name")
                            .desired_width(300.0),
                    );
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = remove {
            config.shortcuts.remove(i);
        }
        if ui.button("Add a shortcut").clicked() {
            config.shortcuts.push(Shortcut {
                keys: String::new(),
                run: String::new(),
            });
        }
        ui.add_space(4.0);
        ui.weak("Tip: in the launcher, Ctrl+Shift+C copies what a result opens.");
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

fn color_edit(ui: &mut egui::Ui, rgb: &mut Rgb) {
    let mut c = [(rgb.0 >> 16) as u8, (rgb.0 >> 8) as u8, rgb.0 as u8];
    if ui.color_edit_button_srgb(&mut c).changed() {
        rgb.0 = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
    }
}

/// A text box for keys, with the reason under it when they don't parse.
fn keys_edit(ui: &mut egui::Ui, keys: &mut String, hint: &str) {
    ui.vertical(|ui| {
        ui.add(
            egui::TextEdit::singleline(keys)
                .hint_text(hint.to_owned())
                .desired_width(160.0),
        );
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
