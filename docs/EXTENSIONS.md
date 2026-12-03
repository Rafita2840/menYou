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

Plugins with their own interface come later and get their own decision.
