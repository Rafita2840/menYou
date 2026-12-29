# Extensions

## Script commands

Any script in the `scripts` folder next to your config file (`%USERPROFILE%\.config\menyou\scripts`) is a launcher command (D9). The launcher's "Open MenYou scripts folder" command creates and opens it. New scripts show up the next time you open the launcher.

Scripts can be `.ps1`, `.bat`, `.cmd`, `.py`, `.pyw`, `.js`, `.vbs`, `.ahk`, `.exe` or `.lnk`. Files starting with `.` or `_` are skipped.

A few comment lines near the top (the first 40 lines) describe it. Any comment style works, since only the `@menyou.` part counts:

```powershell
# @menyou.title Restart audio
# @menyou.description Restarts the Windows audio service
# @menyou.mode silent
# @menyou.keywords sound fix

Restart-Service Audiosrv -Force
```

| Line | Meaning |
|---|---|
| `@menyou.title` | The name shown in the launcher. Without it, the file name. |
| `@menyou.description` | Shown in grey after the name. |
| `@menyou.mode` | `silent` (default): no window. `terminal`: in a console that stays open, so you can read the output. |
| `@menyou.keywords` | Other words the launcher finds it by. |

How each kind runs:

- `.ps1`: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File <script>`, hidden, or with `-NoExit` in terminal mode.
- `.bat`, `.cmd`: hidden, or with `cmd /k` in terminal mode.
- Anything else opens as a double click would: `.py` with Python, `.ahk` with AutoHotkey, and so on.

The script runs in the scripts folder. Ctrl+Enter runs it as administrator. To run one from a key, add it to `shortcuts` as `script:<file name>`.

## Gallery

MenYou ships a small gallery of ready-made script commands. Open the launcher, search "gallery" (or "install"), and pick "Script command gallery": Enter on a script copies it into your scripts folder, where it is a command like any other, and yours to read and change. A script already there is left alone.

| Script | Does |
|---|---|
| Toggle dark mode | Switches Windows and apps between light and dark. |
| Toggle hidden files | Shows or hides hidden files in File Explorer. |
| Copy a new GUID | Puts a new random GUID on the clipboard. |
| Copy the date and time | Puts the current time, ISO 8601 style, on the clipboard. |
| Show my IP addresses | Lists this PC's network addresses and its public one (asks api.ipify.org). |
| Show free disk space | Lists every drive with its free and total space. |
| Check the internet connection | Pings 1.1.1.1 four times. |
| Turn off the screen | Turns off the monitors until the mouse moves. |

The scripts live in the [`gallery`](../gallery) folder of the repository and are built into `menyou.exe`, so the gallery works offline. To add one, put the script there with a full header (title and description), add it to `SCRIPTS` in `crates/menyou-launcher/src/gallery.rs` (a test fails until you do), and send a pull request. Gallery scripts must be readable, do one thing, need no admin rights, and change nothing that can't be changed back.

## Plugins

Plugins with their own interface (likely WebAssembly, D9) are not built yet. Whether and how to build them is decision D14, still open; see [DECISIONS.md](DECISIONS.md).
