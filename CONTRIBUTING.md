# Contributing to MenYou

Thanks for helping. Bug reports, ideas, docs and pull requests are all welcome, and you don't need to be a Windows or Rust expert to start.

## Before you start

- **Questions and ideas:** open a [Discussion](https://github.com/Rafita2840/menYou/discussions).
- **Bugs:** open an issue with the bug template. Include your Windows build (`winver`), your monitors and their scaling, and the end of `%LOCALAPPDATA%\menyou\logs\menyou.log`.
- **Features:** open an issue first so we can agree on the shape before you write code.
- **Security problems:** do not open a public issue; see [SECURITY.md](SECURITY.md).

## Read these first

The docs are the spec. A change that contradicts them updates the doc in the same pull request, with a reason.

1. [`docs/DECISIONS.md`](docs/DECISIONS.md): what is decided. Pending decisions are not implemented until they are resolved in an issue.
2. [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): crates, threads, Windows APIs per feature, and the resource budgets.
3. [`docs/CONFIG.md`](docs/CONFIG.md): the config schema.

## Setting up

- Windows 11 23H2 or later.
- [rustup](https://rustup.rs); the toolchain in `rust-toolchain.toml` installs on first build.
- Visual Studio 2022 Build Tools with "Desktop development with C++".

```powershell
cargo build --workspace               # also builds menyou_trayhook.dll, which the tray needs next to menyou.exe
cargo test --workspace
cargo run -p menyou                    # right-click the bar and choose "Quit MenYou", or press Ctrl+C
cargo run -p menyou -- --restore-taskbar
```

MenYou hides the Windows taskbar while it runs. It comes back when MenYou quits, panics or is killed (a small watchdog process restores it). If you ever end up without one, run `menyou --restore-taskbar` or restart "Windows Explorer" in Task Manager. The log is in `%LOCALAPPDATA%\menyou\logs\menyou.log` (`MENYOU_LOG=debug` for more).

`menyou-core` holds logic with no Windows UI code, so most of it builds and tests on any OS.

## Rules for changes

- **The resource budget is a feature.** Idle private memory stays under 30 MB and idle CPU under 0.1%. A pull request that touches runtime code states its measured numbers: start a release build (`cargo build --release`, then `cargo run --release -p menyou`), then run `powershell -ExecutionPolicy Bypass -File tools/perf.ps1` and paste its table into the pull request.
- **No polling** where Windows offers an event. If something must be sampled, sample it only while it is on screen.
- **No per-frame work for animation.** Animations run in the compositor (Composition springs and keyframes), not from a timer.
- **No heavy dependencies** (an async runtime, a GUI toolkit or browser engine in the main process, a large HTTP client) without discussing it in an issue first.
- **The taskbar always comes back.** Any code that hides Explorer's taskbar must restore it on exit, on panic and after a kill.
- **New config options** go into the Rust types, the settings app (once it exists) and `docs/CONFIG.md` in the same pull request.
- **Unit tests** for pure logic.

## Pull requests

Before opening one, run:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Keep a pull request to one change, link its issue, describe what you saw before and after, and add a screenshot or short clip for anything visible. Fill in the template's checklist. Pull requests are squash-merged.

## Labels

- **Type:** `bug`, `feature`, `docs`, `chore`, `perf`
- **Area:** `area:bar`, `area:launcher`, `area:tray`, `area:config`, `area:settings`, `area:extensions`, `area:nutch`, `area:infra`
- **Status:** `needs-decision`, `needs-repro`, `blocked`
- **Newcomers:** `good first issue`, `help wanted`
- **Priority:** `P0`, `P1`, `P2`

## License

MenYou is released under the [MIT license](LICENSE). By submitting a contribution you agree that it is released under the same license.

## Code of conduct

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
