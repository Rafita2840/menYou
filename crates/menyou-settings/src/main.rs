//! The MenYou settings app (T26): a window that edits `config.yaml`. MenYou picks
//! each save up through live reload. It is a separate process started only when
//! opened (D7), drawn with egui (D13), so it costs MenYou nothing while closed.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod owner;

#[cfg(windows)]
fn main() {
    let path = app::config_path(std::env::args_os().skip(1));
    let owner = owner::pid(std::env::args_os().skip(1)).and_then(owner::Owner::open);
    if let Err(e) = app::run(path, owner) {
        eprintln!("menyou-settings: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("menyou-settings runs on Windows only.");
}
