# Decisions

Status: **Decided** is final until a pull request changes it with a reason. **Pending** must not be implemented until it is resolved in its issue (label `needs-decision`).

| # | Topic | Status | Decision |
|---|-------|--------|----------|
| D1 | Purpose | Decided | MenYou **replaces** the Windows taskbar: it hides Explorer's taskbar while it runs and draws its own bar on every monitor. It does not patch Explorer's code. (2026-12-02) |
| D2 | Taskbar comes back | Decided | Explorer's taskbar is restored on exit, on panic, after MenYou is killed (watchdog), and on uninstall. |
| D3 | Minimum Windows | Decided | Windows 11 23H2 or later, x64. No Windows 10 code paths. (2026-12-02) |
| D4 | License | Decided | MIT, so code can move freely between MenYou and nutch. (2026-12-02) |
| D5 | Language and rendering | Decided | Rust with the `windows` crate (windows-rs). Bar and launcher are `Windows.UI.Composition` visuals driven from Win32; text and icons drawn with Direct2D/DirectWrite only when they change. No GUI toolkit, async runtime or browser engine in the main process. |
| D6 | Resource budget | Decided | Idle: under 30 MB private memory and under 0.1% CPU with the bar on every monitor. Measured in every pull request that touches runtime code. |
| D7 | Processes | Decided | One process (`menyou.exe`) for the bars and the launcher; the launcher window and its search state are created on demand. The settings app is a separate process started on demand. |
| D8 | Config | Decided | YAML at `%USERPROFILE%\.config\menyou\config.yaml` (override with `--config` or `MENYOU_CONFIG`), JSON Schema generated from the Rust types, live reload. |
| D9 | Extensions | Decided | Script commands first: any executable with a metadata header becomes a launcher command. Sandboxed plugins (likely WebAssembly) come later and get their own decision. |
| D10 | nutch | Decided | MenYou owns the bottom bar and the launcher; [nutch](https://github.com/fmgoliveira/nutch) owns the top island. MenYou talks to nutch through nutch's loopback hook endpoint and serves a named pipe nutch can use. |
| D11 | Tray icons | Decided | MenYou hosts its own tray through `menyou-trayhook`, a small hook DLL in Explorer built like nutch's `nutch-trayhook`: it only watches the tray's messages and copies them to MenYou, and never changes Explorer's windows. Both apps can run their own hook side by side, and neither needs the other. (2026-12-03) |
| D12 | Launcher hotkey | Decided | `Ctrl+Alt+Space` by default (`launcher.hotkey`), clear of nutch (`Win+Alt+Space`, `Win+Alt+N`) and PowerToys (`Alt+Space`). The Claude desktop app's quick entry uses it too: move one of them, and the launcher's "Ask Claude" row hands a search to Claude. A shortcut another app holds is reported, not lost silently. (2026-12-03) |
| D13 | Settings app toolkit | Decided | egui/eframe like nutch, with the OpenGL (glow) backend. The settings app is a separate process started on demand, so the toolkit never counts toward the idle budget. (2026-12-05) |
| D14 | Plugins (WASM) | Pending | Phase 4 ships the script command gallery and does **not** build WebAssembly plugins or an extension store. A WASM runtime is a heavy dependency against D6, and script commands cover most uses today. This was chosen for Phase 4 by the project's coordinator, not yet by the maintainer, and is easy to change: Rafael decides whether plugins come later, and with which runtime (wasmtime or a lighter interpreter), after measuring memory. (2026-12-22) |
