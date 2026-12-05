//! Finding, creating, loading and watching the config file (T05, D8).

use std::path::{Path, PathBuf};

use menyou_core::config::Config;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// `--config`, else `MENYOU_CONFIG`, else `%USERPROFILE%\.config\menyou\config.yaml`.
pub fn resolve(arg: Option<PathBuf>) -> PathBuf {
    arg.or_else(|| std::env::var_os("MENYOU_CONFIG").map(PathBuf::from))
        .unwrap_or_else(|| {
            let home = std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default();
            home.join(".config").join("menyou").join("config.yaml")
        })
}

/// Loads the config, creating the file with the defaults on first run and writing the
/// schema next to it. A file that can't be read or parsed gives the defaults and a log line.
pub fn load_or_create(path: &Path) -> Config {
    let dir = path.parent().unwrap_or(Path::new("."));
    if let Err(e) = std::fs::create_dir_all(dir) {
        log::warn!("can't create {}: {e}", dir.display());
    }
    // Kept up to date with this version of MenYou, so editors complete the right keys.
    if let Err(e) = std::fs::write(dir.join("config.schema.json"), Config::schema_json()) {
        log::warn!("can't write the config schema: {e}");
    }
    if let Err(e) = std::fs::write(dir.join("theme.schema.json"), Config::theme_schema_json()) {
        log::warn!("can't write the theme schema: {e}");
    }
    // Made up front so the watcher sees theme files added later.
    let _ = std::fs::create_dir_all(themes_dir(path));
    if !path.exists() {
        match std::fs::write(path, Config::default_file()) {
            Ok(()) => log::info!("created {}", path.display()),
            Err(e) => log::warn!("can't create {}: {e}", path.display()),
        }
    }
    read(path).unwrap_or_default()
}

/// Reads and parses the file, logging why if it can't.
fn read(path: &Path) -> Option<Config> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => {
            log::error!("can't read {}: {e}", path.display());
            return None;
        }
    };
    let themes = themes_dir(path);
    let load = |name: &str| std::fs::read_to_string(themes.join(format!("{name}.yaml"))).ok();
    match Config::from_yaml_themed(&text, load) {
        Ok(config) => Some(config),
        Err(e) => {
            log::error!(
                "{} is not valid, keeping the last good config: {e}",
                path.display()
            );
            None
        }
    }
}

/// The folder theme files are read from: `themes` next to the config (T29).
pub fn themes_dir(config: &Path) -> PathBuf {
    config.parent().unwrap_or(Path::new(".")).join("themes")
}

/// Watches the file's folder (editors often replace the file rather than write it)
/// and its `themes` folder, and calls `on_change` with each new valid config. Keep
/// the returned watcher alive.
pub fn watch(
    path: &Path,
    on_change: impl Fn(Config) + Send + 'static,
) -> Option<RecommendedWatcher> {
    let file = path.to_path_buf();
    let name = path.file_name()?.to_os_string();
    let handler = move |result: notify::Result<notify::Event>| {
        let Ok(event) = result else { return };
        let ours = event.paths.iter().any(|p| {
            p.file_name() == Some(name.as_os_str())
                || (p.parent().and_then(Path::file_name) == Some("themes".as_ref())
                    && p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("yaml")))
        });
        if ours
            && matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_))
            && let Some(config) = read(&file)
        {
            on_change(config);
        }
    };
    let mut watcher = match notify::recommended_watcher(handler) {
        Ok(watcher) => watcher,
        Err(e) => {
            log::warn!("config changes won't apply live: {e}");
            return None;
        }
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    if let Err(e) = watcher.watch(dir, RecursiveMode::NonRecursive) {
        log::warn!("config changes won't apply live: {e}");
        return None;
    }
    let themes = themes_dir(path);
    if themes.is_dir()
        && let Err(e) = watcher.watch(&themes, RecursiveMode::NonRecursive)
    {
        log::warn!("theme changes won't apply live: {e}");
    }
    Some(watcher)
}

/// Rewrites only the `pinned:` list in the config file, keeping the rest as written.
pub fn save_pinned(path: &Path, pinned: &[String]) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    std::fs::write(path, menyou_core::pins::set_pinned(&text, pinned))
}
