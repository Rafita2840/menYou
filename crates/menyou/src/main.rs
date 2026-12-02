//! MenYou: a customizable taskbar and launcher for Windows 11.
//!
//! Phase 0 skeleton. The bar arrives with the Phase 0 spike (see the roadmap
//! in README.md and docs/ARCHITECTURE.md).

fn main() {
    let config = menyou_core::config::Config::default();
    println!(
        "MenYou {} (pre-alpha): bar at the {:?} edge, {} px high. Nothing to show yet.",
        env!("CARGO_PKG_VERSION"),
        config.bar.position,
        config.bar.height
    );
}
