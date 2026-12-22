<div align="center">

# MenYou

**Your taskbar, your way.**
An open-source taskbar for Windows 11 with a Raycast-style launcher built in. Native Rust, light enough to forget it's running.

[![CI](https://github.com/Rafita2840/menYou/actions/workflows/ci.yml/badge.svg)](https://github.com/Rafita2840/menYou/actions/workflows/ci.yml)
![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-orange)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

</div>

> **MenYou is pre-alpha.** It replaces the taskbar with its own bar (start button, apps, tray, clock) and has a launcher on `Ctrl+Alt+Space`. This is the right time to help shape it: read the [plan](#roadmap), pick an issue, or open a discussion.

The name plays on *menu*, with the **U** standing for **you**: every part of the bar is yours to change.

## What it will do

- **Replace the Windows taskbar** on every monitor: pinned and running apps, a start button, a clock and a tray. Position, size, alignment, items, order and look all come from one config file, with a settings app on top.
- **A launcher on a hotkey**: search apps, Store apps, files, Windows settings and system commands, with fuzzy matching. Type `=` for a calculator, open your clipboard history, snap and move windows. Bind any action to a shortcut.
- **Script commands**: drop a script in a folder and it becomes a launcher command, in any language, or install a ready-made one from the gallery.
- **Scroll on the bar** to switch virtual desktops, and **start with Windows** if you like.
- **Stay out of the way**: under 30 MB of memory and under 0.1% CPU when idle, measured on every change.
- **Pair with [nutch](https://github.com/fmgoliveira/nutch)**: nutch owns the top of the screen, MenYou the bottom, and they look and talk like one shell.

If MenYou exits or crashes, the Windows taskbar always comes back. If it ever doesn't, run `menyou --restore-taskbar`, or restart "Windows Explorer" from Task Manager.

![The MenYou bar: start button, apps, tray and clock](docs/images/bar-phase1.png)

![The MenYou launcher: apps found for "intel", and Ask Claude](docs/images/launcher-phase2.png)

## Resource use

Measured with [`tools/perf.ps1`](tools/perf.ps1) on a release build, idle, 12 logical processors (Phase 3, 2026-12-06: bars with a gradient background, start button, apps, tray and clock; launcher icons preloaded; previews, window picker and settings app built in):

| Process | Private memory | CPU |
|---|---|---|
| `menyou` (bars, launcher, previews and picker) | 20.6 MB | 0.040% |
| watchdog | 0.7 MB | 0.000% |
| **Total** | **21.3 MB** | **0.040%** |

Phase 2 (2026-12-04, 8 logical processors) measured 22.5 MB and 0.006% in total. The settings app is its own process, started only when opened, so it is not counted.

The launcher's index of apps, settings and commands stays in memory so results show at once, and so do its icons: once the index is built, every entry's icon loads in the background, so searching never waits for them. That costs about 8 MB over the 14.4 MB measured before icons were preloaded. Its window and results are dropped when it closes. Phase 0's empty glass bars used 2.6 MB in total; most of the difference is Direct2D and the software Direct3D device that draw icons and text.

The budget is under 30 MB and 0.1% CPU (D6).

## Requirements

- Windows 11 23H2 or later (x64). Windows 10 is not supported.

## Install

Once the first release is out:

```powershell
winget install Rafita2840.MenYou
menyou
```

Or download the zip from [Releases](https://github.com/Rafita2840/menYou/releases), unpack it anywhere and run `menyou.exe`. Quit with `menyou --quit` (or "Quit MenYou" on the bar's right-click menu) before uninstalling.

## Build from source

You need [rustup](https://rustup.rs) (the toolchain pinned in `rust-toolchain.toml` installs on first build) and the Visual Studio 2022 Build Tools with the "Desktop development with C++" workload.

```powershell
git clone https://github.com/Rafita2840/menYou
cd menYou
cargo build --release
cargo test --workspace
```

`cargo build --release` also builds `menyou_trayhook.dll` next to `menyou.exe`; the tray needs it, so build once before running.

### Run

```powershell
cargo run --release -p menyou
```

The Windows taskbar hides while MenYou runs and comes back when it quits (Ctrl+C in the terminal, or Quit MenYou from the bar's right-click menu). Logs are in `%LOCALAPPDATA%\menyou\logs`.

### Measure resource use

With MenYou running, in another terminal:

```powershell
powershell -ExecutionPolicy Bypass -File tools/perf.ps1
```

It lets MenYou settle, samples it for 60 s and prints the table under [Resource use](#resource-use). Run it on every change that could affect idle cost.

## Roadmap

| Phase | Goal | Gate to move on |
|---|---|---|
| 0. Foundations | Repo, CI, docs; a spike that reserves the screen edge, hides and restores Explorer's taskbar, and draws one glass window | Empty bar on every monitor under 15 MB idle, and the native taskbar always comes back |
| 1. A bar you can live with | Pinned and running apps, start button, clock, tray, config with live reload, installer | Used as the only taskbar for a week |
| 2. Launcher (v0.1) | App, Store app, settings and command search, global shortcuts, script commands | Under 30 MB and 0.1% CPU idle |
| 3. Polish | Settings app, hover previews and window picker, animations from MenYou's buttons, bar backgrounds and themes, quick terminal, winget | v0.3 under 30 MB idle (nutch work comes later) |
| 4. Power features | File search, clipboard history, calculator, window actions, scroll to switch desktops, start with Windows, script gallery (plugins: D14, open) | v1.0 |

## Docs

- [`docs/DECISIONS.md`](docs/DECISIONS.md): what is decided and why.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): crates, threads, Windows APIs and resource budgets.
- [`docs/CONFIG.md`](docs/CONFIG.md): the config file, the launcher and shortcuts.
- [`docs/EXTENSIONS.md`](docs/EXTENSIONS.md): script commands.

## Contributing

Ideas, bug reports and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md); issues labelled [`good first issue`](https://github.com/Rafita2840/menYou/labels/good%20first%20issue) are a good way in. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md), and report security problems as described in [SECURITY.md](SECURITY.md).

## License

MenYou is released under the [MIT license](LICENSE).
