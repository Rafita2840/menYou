//! MenYou: a customizable taskbar and launcher for Windows 11.
//!
//! Phase 0: an empty bar on every monitor that replaces Explorer's taskbar,
//! and the machinery that always gives the taskbar back (D1, D2).

// Release builds have no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod logger;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod watchdog;

use args::Command;

fn main() {
    let command = match args::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    match command {
        Command::Help => println!("{}", args::USAGE),
        Command::Version => println!("menyou {}", env!("CARGO_PKG_VERSION")),
        other => std::process::exit(run(other)),
    }
}

#[cfg(windows)]
fn run(command: Command) -> i32 {
    match command {
        Command::Run => {
            logger::init("menyou");
            app::run()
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
        Command::Help | Command::Version => 0,
    }
}

#[cfg(not(windows))]
fn run(_: Command) -> i32 {
    eprintln!("MenYou runs on Windows 11 only.");
    1
}
