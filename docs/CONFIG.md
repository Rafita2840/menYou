# Config

The config lives in `%USERPROFILE%\.config\menyou\config.yaml`. Start MenYou with `--config <file>`, or set `MENYOU_CONFIG`, to use another file.

- **First run** creates the file with the defaults.
- **Live reload:** changes apply as soon as you save the file, with no restart.
- **Mistakes are safe:** a file that doesn't parse, or has an unknown key or a value out of range, is refused as a whole. MenYou keeps the last good config and writes the reason, with the line, to `%LOCALAPPDATA%\menyou\logs\menyou.log`.
- **Completion in your editor:** MenYou writes `config.schema.json` next to the file on every start, and the file's first line points at it. VS Code with the YAML extension (and other editors using yaml-language-server) then completes and checks keys. `menyou --print-schema` prints the same schema.

The Rust types are in `crates/menyou-core/src/config.rs`. A new key goes into those types, the settings app and this page in the same pull request.

```yaml
bar:
  position: bottom   # bottom | top
  height: 48         # px at 100% scaling, 24 to 128
  alignment: center  # left | center
pinned:
  - Microsoft.WindowsTerminal_8wekyb3d8bbwe!App
  - C:\Program Files\Mozilla Firefox\firefox.exe
```

## `bar`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `position` | `bottom` \| `top` | `bottom` | Screen edge the bar sits on. At the top, the bar leaves room for nutch's island. |
| `height` | integer, 24 to 128 | `48` | Height in pixels at 100% scaling. |
| `alignment` | `left` \| `center` | `center` | Where the start button and the app icons line up. |

## `pinned`

A list of apps kept on the bar, in order, before the other running apps. Default: empty.

Each entry is one of:

- an **AppUserModelID**, such as `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App` (packaged apps, and programs that set one). The Apps folder (`shell:AppsFolder` in Explorer) lists them.
- the **path of a program or shortcut**, such as `C:\Program Files\Mozilla Firefox\firefox.exe` or `%APPDATA%\Microsoft\Windows\Start Menu\Programs\App.lnk`. `%VARIABLES%` are expanded. A shortcut's running windows show on its button.

"Pin to bar" and "Unpin from bar" in an app's right-click menu rewrite only this list in the file, keeping your comments and other keys.
