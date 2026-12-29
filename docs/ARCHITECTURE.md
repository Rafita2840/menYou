# Architecture

MenYou is one Win32 process that draws its bars and launcher with Windows Composition, plus a settings app started on demand. Slow work runs on worker threads that send messages to the UI thread; the UI thread redraws only what changed, and DWM runs every animation. Idle, MenYou does no work.

```
config.yaml ──► menyou-core (state) ──► UI thread: bar per monitor, launcher ──► DWM (glass, animation, thumbnails)
                     ▲
Windows shell ──► worker threads: shell watcher, launcher index, script commands
nutch ◄──► nutch link: hook client (port 18923) and \\.\pipe\menyou
```

## Crates

| Crate | Holds | Windows UI code? |
|---|---|---|
| `menyou` | The app: windows per monitor, launcher window, hotkeys, wiring | Yes |
| `menyou-core` | Config types, state, layout, search ranking. Unit tested | No |
| `menyou-shell` | App bar, hiding and restoring Explorer's taskbar, window list, icons, launching | Yes |
| `menyou-render` | Composition visuals, glass, text, animation | Yes |
| `menyou-launcher` | Launcher sources and actions | Some |
| `menyou-ext` | Script commands, later the plugin host | Some |
| `menyou-ipc` | The named pipe protocol and a client library | Some |
| `menyou-settings` | The settings app (separate process, egui/eframe with OpenGL, D13): edits a copy of the config and writes back only the top-level keys that changed | Yes |
| `menyou-trayhook` | The tray hook library Explorer loads (D11): copies tray messages, nothing else | Yes |

## Windows APIs per feature

| Feature | API | Notes |
|---|---|---|
| Reserve the screen edge | `SHAppBarMessage` (`ABM_NEW`, `ABM_QUERYPOS`, `ABM_SETPOS`, `ABM_REMOVE`) | One app bar per monitor; react to `ABN_POSCHANGED` and display changes |
| Hide Explorer's taskbar | `FindWindow("Shell_TrayWnd")`, `Shell_SecondaryTrayWnd`, `ShowWindow`, auto-hide state via `ABM_SETSTATE` | Restore on exit, panic, kill (watchdog) and Explorer restart (`TaskbarCreated`) |
| Running apps | `EnumWindows` with the taskbar's rules (nutch's, in `menyou_core::apps`), `RegisterShellHookWindow`, `SetWinEventHook` (shown, hidden, cloaked, foreground) | Grouped by AppUserModelID, else the executable's path. Listed again 40 ms after a burst of events; no timer otherwise |
| Icons | `IShellItemImageFactory` for the AppUserModelID or path, the window's own icon as fallback | Loaded on the `icons` worker thread, decoded at display size only, kept as Direct2D bitmaps while their app is on the bar |
| Launching | `ShellExecuteEx`: a path as is, an AppUserModelID as `shell:AppsFolder\<id>` (packaged apps too) | |
| Start button | The launcher, or the Windows key through `SendInput` (`bar.start_button: windows`) | |
| Clock | `GetTimeFormatEx` / `GetDateFormatEx` with the user's formats | One-shot coalescable timer aimed at the next minute; also `WM_TIMECHANGE`, `WM_SETTINGCHANGE` and resume |
| Tray | `menyou_trayhook.dll`, a `WH_CALLWNDPROC` hook on Explorer's taskbar thread, copies `Shell_NotifyIcon`'s `WM_COPYDATA` to the hidden `MenYou.TrayHost` window; `TaskbarCreated` broadcast gathers icons already there; clicks go to the app with `SendNotifyMessage` (D11) | Read-only, like nutch's hook, so both run side by side. Pictures are read while the message is handled; redraws settle 150 ms. No library next to `menyou.exe`: no tray, and a log line |
| Bar background | `CreateHostBackdropBrush` (glass), `CreateColorBrush`, `CreateLinearGradientBrush` on the tint visual, or no brush (T23) | Changed in place; no rebuild |
| Hover previews and window picker | `DwmRegisterThumbnail` in a `MenYou.Picker` tool window over the button; `WS_EX_NOACTIVATE` while it is a preview (T24, T25) | DWM draws them; no app work per frame. Opened after 400 ms on a button, closed 300 ms after the pointer leaves; the window and thumbnails exist only while open |
| Minimize and restore animations | Not done: Explorer's (T27 no-go) | Windows *sends* `HSHELL_GETMINRECT` only to the "task manager" window; ordinary shell hook windows get it posted, too late to answer. `SetTaskmanWindow` is refused while Explorer is the shell (tested 2026-12-06), so windows animate to the screen centre where Explorer's hidden bar is. Revisit only if MenYou ever runs as the shell. `bar.minimize_animation: false` turns the animation off with `SPI_SETANIMATION`, not saved; restored on quit, sign-out, and by the watchdog after a kill (`%LOCALAPPDATA%\menyou\animation-off` marker) |
| Hotkeys | `RegisterHotKey` on the control window, `MOD_NOREPEAT` | The launcher's and the `shortcuts`; re-registered when the config changes. A key another app holds is logged, and the launcher shows it |
| Launcher window | A `WS_POPUP` tool window with the same glass as the bars, `DWMWA_WINDOW_CORNER_PREFERENCE` rounded, text typed through `WM_CHAR` | Created when opened and destroyed when closed, with its query, results and icons (D7) |
| App index | `SHGetKnownFolderItem(FOLDERID_AppsFolder)` enumerated with `BHID_EnumItems`: Start menu shortcuts and Store apps, each with its parsing name | Built on the `launcher` worker thread at start, and again when the launcher opens 30 s or more after the last build; no folder watching, so no idle cost |
| Launcher icons | `IShellItemImageFactory`, as for the bar | Loaded on the `launcher` thread for the rows shown only |
| Script commands | The `scripts` folder next to the config, read with the index; `ShellExecuteEx` (PowerShell with `-File`, `cmd /k` for terminal mode) | D9 |
| System commands | `LockWorkStation`, `SetSuspendState`, `shutdown.exe`, `SHEmptyRecycleBinW` | |
| Settings search | `ms-settings:` URIs | Static list with search keywords |
| Start with Windows | `HKCU\...\CurrentVersion\Run\MenYou`, kept in step with `start_with_windows` at start and on change | Clears Task Manager's "Disabled" (`StartupApproved\Run`) only when the key is switched on while MenYou runs |
| Calculator | `menyou_core::calc`, a small recursive-descent parser | No Windows API; evaluated on every keystroke |
| File search | WinRT `StorageFolder::CreateItemQueryWithOptions` on the user folder, `IndexerOption::OnlyUseIndexerAndOptimizeForIndexedProperties`, AQS `System.FileName:~="…"` per word | On the `launcher` thread, from 3 characters; only the latest search runs. One icon per file type. Nothing kept once the launcher closes |
| Clipboard history | `AddClipboardFormatListener` on the control window (`WM_CLIPBOARDUPDATE`), only while `launcher.clipboard_history > 0` | Memory only. Skips `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore`, and `CanIncludeInClipboardHistory` = 0. Paste: `SetForegroundWindow` on the window you were in, then Ctrl+V through `SendInput` |
| Window actions | `ShowWindow`, `SetWindowPos`, `DWMWA_EXTENDED_FRAME_BOUNDS` for the visible frame, the monitor's work area | On the window in front when the launcher opened, or when a shortcut fires; never on MenYou's own windows, the desktop or taskbars |
| Switch virtual desktops | Ctrl+Win+Left/Right through `SendInput` on `WM_MOUSEWHEEL` / `WM_MOUSEHWHEEL` over a bar | No public API exists; the internal one breaks between builds. Wheel amounts add up to whole notches (touchpads) |
| Script gallery | Scripts in the repository's `gallery` folder, built in with `include_str!` | Installing copies one into the scripts folder (UTF-8 with BOM for PowerShell 5) |

## Drawing (D5)

`menyou-render` owns one `Compositor` on the UI thread (with its `DispatcherQueueController`). Each bar window is created with `WS_EX_NOREDIRECTIONBITMAP` and `DWMWA_USE_HOSTBACKDROPBRUSH`, and gets a `DesktopWindowTarget` with two sprite visuals: the host backdrop brush (what is behind the window, blurred by DWM) and a tint on top. When "Transparency effects" is off in Windows (read from the registry on `WM_SETTINGCHANGE`), the backdrop is hidden and the tint is opaque. DWM does all the drawing; MenYou only changes the tree when something changes. If Composition is unavailable, the bars fall back to a GDI solid colour.

Over the tint sits a content visual: one `CompositionDrawingSurface` per bar, the bar's size, drawn with Direct2D and DirectWrite on a WARP Direct3D device (as nutch does, so no graphics driver loads into the process). `menyou/src/scene.rs` turns the state into a list of shapes (rounded rectangles, icon bitmaps, text) and the whole bar is drawn in one pass, only when something on it changes: an app opens or closes, the front window changes, an icon arrives, the pointer moves onto another item, or the minute changes.

## Keeping the taskbar safe (D2)

Hiding Explorer's taskbar is the riskiest thing MenYou does, so every way out restores it:

| How MenYou stops | Who restores the taskbar |
|---|---|
| Quit from the bar's menu, `menyou --quit`, Ctrl+C | MenYou, on `WM_CLOSE` |
| Sign out or shut down | MenYou, on `WM_QUERYENDSESSION`, while Explorer is still fully there (hidden again on `WM_ENDSESSION` if the shutdown is cancelled) |
| Shut down faster than MenYou could restore | `menyou --logon-restore`, a one-shot `RunOnce` entry written while the taskbar is hidden and removed when it is back. Windows runs it at the next sign-in; it does nothing when MenYou starts with Windows anyway, which keeps the saved setting |
| Panic | The panic hook, before the process ends |
| Killed (Task Manager, crash in a dependency) | The watchdog: a second `menyou.exe --watchdog <pid>` that waits on MenYou's process handle. It is started with Explorer as its parent (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`), because Task Manager's "End task" ends a whole app group, children included |
| Anything else | `menyou --restore-taskbar`, or restarting Explorer |

`menyou_shell::taskbar::hide` first writes `%LOCALAPPDATA%\menyou\taskbar-hidden` with the user's own auto-hide setting; whoever restores reads it, puts the setting back (also in Explorer's saved `StuckRects3`, in case Explorer is already saving for a shutdown), shows every `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` and deletes the file. The file is deleted only when Explorer's taskbar was there to restore: deleting it while Explorer is gone (a shutdown, where the watchdog can outlive Explorer) made the next start save "auto-hide on" as the user's own setting. The file's presence is what tells the watchdog MenYou died without restoring. While hidden, a `SetWinEventHook(EVENT_OBJECT_SHOW)` on Explorer's process hides the taskbar again when Explorer shows it (no timer), and the `TaskbarCreated` broadcast re-hides it and re-registers the app bars after Explorer restarts.

## Budgets

| Measure | Budget |
|---|---|
| Idle private working set, bar on every monitor | < 30 MB |
| Idle CPU over 60 s | < 0.1% |
| Launcher open to first results | < 100 ms (the index is kept in memory, so results come from it at once) |

Measure with `tools/perf.ps1` on a release build: it samples MenYou and its watchdog for 60 s and prints a table for the pull request. Task Manager's "Memory" column shows the same private working set.
