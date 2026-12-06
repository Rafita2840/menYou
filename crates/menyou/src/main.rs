//! MenYou: a customizable taskbar and launcher for Windows 11.
//!
//! A bar on every monitor that replaces Explorer's taskbar, with the start button,
//! the apps and the clock, and the machinery that always gives the taskbar back
//! (D1, D2).

// Release builds have no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod logger;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod config_file;
#[cfg(windows)]
mod launcher;
#[cfg(windows)]
mod picker;
#[cfg(windows)]
mod scene;
#[cfg(windows)]
mod watchdog;

use args::Command;

fn main() {
    attach_terminal();
    let args = match args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    match args.command {
        Command::Help => println!("{}", args::USAGE),
        Command::Version => println!("menyou {}", env!("CARGO_PKG_VERSION")),
        Command::PrintSchema => print!("{}", menyou_core::config::Config::schema_json()),
        _ => std::process::exit(run(args)),
    }
}

#[cfg(windows)]
fn run(args: args::Args) -> i32 {
    match args.command {
        Command::Run => {
            logger::init("menyou");
            app::run(config_file::resolve(args.config))
        }
        Command::RestoreTaskbar => {
            logger::init("menyou");
            log::info!("--restore-taskbar");
            menyou_shell::taskbar::restore();
            0
        }
        Command::Quit => app::quit_running(),
        Command::Watchdog(pid) => {
            logger::init("watchdog");
            watchdog::run(pid)
        }
        Command::Help | Command::Version | Command::PrintSchema => 0,
    }
}

#[cfg(not(windows))]
fn run(_: args::Args) -> i32 {
    eprintln!("MenYou runs on Windows 11 only.");
    1
}

/// Release builds are GUI programs with no console of their own, so Ctrl+C in the terminal
/// that started them would never arrive, and `--help` or `--quit` would print nothing.
/// Join that terminal's console when there is one; started from Explorer there is none
/// and this does nothing.
#[cfg(windows)]
fn attach_terminal() {
    if !cfg!(debug_assertions) {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
fn attach_terminal() {}
