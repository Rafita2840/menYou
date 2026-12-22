# Changelog

All notable changes to MenYou are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Start with Windows (`start_with_windows`, "Start MenYou with Windows" in the settings app).
- Calculator in the launcher: type `=` first, or plain maths; Enter copies the result.
- File and folder search in the launcher through the Windows Search index (`launcher.file_search`).
- Clipboard history in the launcher, memory only, skipping text password managers mark as private (`launcher.clipboard_history`, `command:clipboard`).
- Window actions: maximize, minimize, restore, close, keep on top, halves, thirds, center, almost maximize, next monitor (`command:window-…`).
- Scroll on the bar to switch virtual desktops (`bar.scroll_desktops`).
- Script command gallery: ready-made scripts that install from the launcher (`command:gallery`).

### Fixed

- The Windows taskbar could come back with auto-hide turned on after a shutdown or restart with MenYou running. MenYou now gives the setting back as soon as Windows asks to end the session, keeps the saved setting until it is really back, and leaves a one-time restore for the next sign-in in case the shutdown outruns it.

## [0.2.0] - 2026-12-07

### Added

- Repository setup: community files, issue and pull request templates, CI, and the Cargo workspace skeleton.
- First design docs: decisions, architecture and config.
- An empty bar on every monitor that reserves the screen edge and replaces Explorer's taskbar, which comes back on quit, sign-out, panic or kill (watchdog). `--quit` and `--restore-taskbar` options. Log file in `%LOCALAPPDATA%\menyou\logs`.
- Glass bars: DWM's blurred backdrop under a dark tint through Windows.UI.Composition, solid when Windows' transparency effects are off.
- Config file created on first run and applied live when saved, with a JSON Schema for editors (`config.schema.json`, `--print-schema`) and `--config <file>` / `MENYOU_CONFIG`.
- Start button, running apps grouped by app (active and flashing states, click to focus or minimize, middle-click or Shift+click for a new window), pinned apps (`pinned` in the config, Pin and Unpin from the right-click menu), and a clock in your own Windows formats. Icons and text drawn with Direct2D and DirectWrite, only when they change.
- System tray: other apps' notification icons on the bar, through MenYou's own read-only hook in Explorer (`menyou_trayhook.dll`, D11), with left, right, middle and double clicks passed to the app.
- Bar backgrounds: glass, solid, gradient or transparent (`bar.background`), with light or dark text picked to stay readable (`bar.text`) and your own accent colour (`bar.accent`).
- Themes: `theme: glass | solid | light | oled`, or your own file in the `themes` folder, which you can share.
- Live previews of an app's windows when the pointer rests on its button, and a window picker when you click an app with several windows.
- Quick terminal: `command:terminal` (and "Quick terminal" in the launcher) brings up the terminal named by `terminal`, Windows Terminal by default.
- Releases on GitHub and winget (`winget install Rafita2840.MenYou`).
- Launcher on `Ctrl+Alt+Space` and the start button: installed and Store apps, Windows settings pages, system and MenYou commands, and script commands, with fuzzy matching, the most used first, and "Ask Claude" for anything else. `launcher.hotkey`, `bar.start_button` and global `shortcuts` in the config.
- `bar.minimize_animation: false` ("Minimize animation" in the settings app) turns off Windows' minimize and restore animation while MenYou runs, since Windows plays it towards the centre of the screen.
- `bar.window_count`: apps with several windows show a stacked plate, like Windows, or a number badge.
- Settings app: saved looks (save the look as a theme, delete it, import and export `.yaml` looks), import and export of the bar settings, the shortcuts or everything, and a larger window that scrolls sideways instead of cutting rows off.
- Icons for `menyou.exe` and the settings app (`tools/icons.py` draws them).

### Fixed

- Windows Input Experience and Settings waiting in the background no longer show as apps on the bar.
- Ctrl+C in the terminal that started a release build now quits MenYou and restores the taskbar, and `--help` / `--quit` print their output there.

[Unreleased]: https://github.com/Rafita2840/menYou/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/Rafita2840/menYou/releases/tag/v0.2.0
