# Config

The config lives in `%USERPROFILE%\.config\menyou\config.yaml`. Start MenYou with `--config <file>`, or set `MENYOU_CONFIG`, to use another file.

- **First run** creates the file with the defaults.
- **Live reload:** changes apply as soon as you save the file, with no restart.
- **Mistakes are safe:** a file that doesn't parse, or has an unknown key or a value out of range, is refused as a whole. MenYou keeps the last good config and writes the reason, with the line, to `%LOCALAPPDATA%\menyou\logs\menyou.log`.
- **Settings app:** "Settings" on the bar's right-click menu, or "Open MenYou settings" in the launcher (search "config" or "settings"), opens `menyou-settings.exe`, which edits every key below. Saving rewrites only the top-level keys you changed (`bar:`, `pinned:`, ...), so comments in the others stay; comments inside a changed key are lost. Changes made in the file while it is open show in the app. Import and Export on the Bar page (bar settings, not the look), on the Launcher and shortcuts page (`launcher`, `shortcuts`, `terminal`) and at the bottom (everything) write and read `.yaml` files with the same keys as this file; an import shows in the app until you save it. Pinned apps are never exported or imported: they are mostly paths on one PC. When MenYou quits, a settings window it opened closes too, unless it has unsaved changes.
- **Completion in your editor:** MenYou writes `config.schema.json` next to the file on every start, and the file's first line points at it. VS Code with the YAML extension (and other editors using yaml-language-server) then completes and checks keys. `menyou --print-schema` prints the same schema.

The Rust types are in `crates/menyou-core/src/config.rs`. A new key goes into those types, the settings app and this page in the same pull request.

```yaml
bar:
  position: bottom   # bottom | top
  height: 48         # px at 100% scaling, 24 to 128
  alignment: center  # left | center
  start_button: launcher  # launcher | windows
  background:
    style: glass     # glass | solid | gradient | transparent
    color: '#1C1C1C'
  text: auto         # auto | light | dark
launcher:
  hotkey: ctrl+alt+space
  clipboard_history: 25  # copied texts kept in memory; 0 turns it off
  file_search: true
start_with_windows: true
shortcuts:
  - keys: ctrl+alt+t
    run: Microsoft.WindowsTerminal_8wekyb3d8bbwe!App
  - keys: win+shift+l
    run: command:lock
  - keys: ctrl+alt+enter
    run: command:terminal
  - keys: ctrl+alt+v
    run: command:clipboard
  - keys: ctrl+alt+left
    run: command:window-left
terminal: wt.exe     # the quick terminal; empty means Windows Terminal or PowerShell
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
| `start_button` | `launcher` \| `windows` | `launcher` | What the start button opens: MenYou's launcher, or Windows' Start menu. |
| `background` | see below | glass | What is drawn behind the bar. |
| `text` | `auto` \| `light` \| `dark` | `auto` | The colour of the clock and the bar's highlights. `auto` picks whichever reads better on the background. |
| `accent` | `windows` \| `'#RRGGBB'` | `windows` | The start button's and the active app's colour, here and in the launcher and window picker. `windows` follows Windows' accent colour. |
| `minimize_animation` | `true` \| `false` | `true` | Whether windows animate as they minimize and restore. Windows aims the animation at its own hidden taskbar, so it plays towards the centre of the screen. `false` turns it off while MenYou runs (Windows' "Animate windows when minimizing and maximizing", which covers maximizing too) and gives it back on quit; the change is never saved, so signing out also brings your own setting back. |
| `scroll_desktops` | `true` \| `false` | `true` | Whether the mouse wheel over the bar (not over the tray) switches virtual desktops: down or right for the next one, up or left for the previous one. Windows has no public way to switch desktops, so MenYou presses Ctrl+Win+Right or Left for you; past the last desktop nothing happens, and Windows makes no new one. |
| `window_count` | `stack` \| `number` \| `off` | `stack` | How an app's button shows that it has more than one window: `stack` draws a second plate behind the highlighted button, as Windows does; `number` puts a badge with the count at the icon's top right. |

### `bar.background`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `style` | `glass` \| `solid` \| `gradient` \| `transparent` | `glass` | `glass` blurs what is behind the bar under `color`; with Windows' transparency effects off it shows `color` alone. `solid` is `color`. `gradient` runs from `color` to `gradient_to`. `transparent` draws nothing, so the wallpaper shows, and the clock gets a shadow to stay readable. |
| `color` | `'#RRGGBB'` \| `windows` | `'#1C1C1C'` | The tint over the glass, the solid colour, or where the gradient starts. `windows` follows Windows' accent colour. Quote a `#` colour: YAML reads `#` as a comment. |
| `opacity` | number, 0 to 1 | `0.72` for glass, `1` otherwise | How much of the colours shows. |
| `gradient_to` | `'#RRGGBB'` \| `windows` | `'#2B2B40'` | Where the gradient ends. |
| `gradient_stops` | list of colours, or `{ color, at }` | empty | More colours between `color` and `gradient_to`, such as `['#FF7E5F', { color: '#FEB47B', at: 0.8 }]`. A colour alone is spaced evenly; `at` places it, from `0` (where `color` is) to `1` (where `gradient_to` is). In the settings app, the slider next to a colour sets `at`, the arrows swap colours, and the text box takes a pasted `#RRGGBB`. |
| `direction` | `horizontal` \| `vertical` | `horizontal` | Which way the gradient runs: left to right, or top to bottom. |

Changes to `background`, `text` and `accent` apply in place, without rebuilding the bars.

## `pinned`

A list of apps kept on the bar, in order, before the other running apps. Default: empty.

Each entry is one of:

- an **AppUserModelID**, such as `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App` (packaged apps, and programs that set one). The Apps folder (`shell:AppsFolder` in Explorer) lists them.
- the **path of a program or shortcut**, such as `C:\Program Files\Mozilla Firefox\firefox.exe` or `%APPDATA%\Microsoft\Windows\Start Menu\Programs\App.lnk`. `%VARIABLES%` are expanded. A shortcut's running windows show on its button.

"Pin to bar" and "Unpin from bar" in an app's right-click menu rewrite only this list in the file, keeping your comments and other keys.

## `launcher`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `hotkey` | keys | `ctrl+alt+space` | Opens and closes the launcher from anywhere (D12). |
| `clipboard_history` | integer, 0 to 200 | `25` | How many copied texts the clipboard history keeps, newest first. `0` turns it off and MenYou stops watching the clipboard. The texts live in memory only: they are never written to disk and are gone when MenYou quits. Text that password managers mark as private (the formats Windows' own clipboard history skips) is never kept. |
| `file_search` | `true` \| `false` | `true` | Whether the launcher also finds files and folders in your user folder by name, through the Windows Search index. Only indexed places are searched (Settings > Privacy & security > Searching Windows), and only from three typed characters on. |

Keys are written as modifiers and one key joined by `+`, in any order and case: `ctrl`, `alt`, `shift`, `win`, then a letter, a digit, `f1` to `f24`, `space`, `enter`, `tab`, `backspace`, `insert`, `delete`, `home`, `end`, `pageup`, `pagedown`, `left`, `up`, `right`, `down`, `pause`, `printscreen` or one of ``; = , - . / ` [ \ ] '``. A key needs a modifier, except F1 to F24.

If another app already holds the keys, MenYou logs it and the launcher says so when you open it from the start button. The Claude desktop app's quick entry also uses `ctrl+alt+space` by default: change one of the two.

The launcher finds installed apps (Start menu and Store), Windows settings pages, commands (`Lock`, `Sleep`, `Restart`, `Shut down`, `Sign out`, `Empty Recycle Bin`, `Open MenYou settings`, `Edit MenYou config file`, `Open MenYou scripts folder`, `Quick terminal`, `Clipboard history`, `Script command gallery`, `Quit MenYou`, and the window actions below), your [script commands](EXTENSIONS.md), and files and folders (`file_search`). What you open most comes first. Under every search, "Ask Claude" opens a new chat with what you typed, ready to send: in the Claude app when it is installed (its `claude://` links), else on claude.ai.

**Calculator.** Start with `=` and the launcher becomes a calculator: the result shows as you type, and Enter copies it. Plain search shows a result too when the text is clearly maths, such as `12*7` or `sqrt 2` (not `7-zip` or `office 365`). It knows `+ - * / ^` (also `×`, `÷`, `x` between numbers, and `**`), `mod`, brackets, a trailing `%` (`200 * 15%` is 30, `200 + 10%` is 220), `pi`, `e`, and `sqrt abs round floor ceil ln log sin cos tan asin acos atan` (radians; `deg 90` turns degrees into radians). Use `.` for decimals; `1_000` and `1 000` group digits.

**Clipboard history.** "Clipboard history" (or `command:clipboard` on a shortcut) opens the launcher on the texts you copied lately, newest first; typing filters them by any of their text. Enter pastes the text into the window you were in, Shift+Enter only copies it. Esc goes back to the search.

**Window actions.** These act on the window you were in when the launcher opened (or, from a shortcut, the window in front): `Maximize window`, `Minimize window`, `Restore window`, `Close window`, `Keep window on top` (again to stop), `Window to left half`, `right half`, `top half`, `bottom half`, `left third`, `center third`, `right third`, `Center window`, `Almost maximize window` (90%) and `Move window to next monitor`. Halves and thirds fill the monitor's free area, so MenYou's bar stays clear.

**Script command gallery.** "Script command gallery" lists ready-made [script commands](EXTENSIONS.md#gallery) that ship with MenYou; Enter copies one into your scripts folder, where you can read and change it.

| Key | Does |
|---|---|
| Enter | Open the selected result; copy the calculator's result; paste a copied text; install a gallery script |
| Shift+Enter | In the clipboard history: copy without pasting |
| Ctrl+Enter | Open as administrator (apps and scripts) |
| Up, Down, Page Up, Page Down, wheel | Move the selection |
| Ctrl+Backspace | Delete the last word |
| Ctrl+V | Paste |
| Ctrl+Shift+C | Copy the result's id, for `shortcuts` |
| Esc | Clear the search, then go back from the clipboard history or gallery, then close |

## `shortcuts`

A list of global keyboard shortcuts. Default: empty. Each entry has:

| Key | Type | Meaning |
|---|---|---|
| `keys` | keys | Written as for `launcher.hotkey`. Two shortcuts, or a shortcut and the launcher, can't share keys. |
| `run` | text | What it opens: an AppUserModelID or the path of a program, shortcut, file or folder; a URI such as `ms-settings:display` or `https://…`; `command:<name>` (`lock`, `sleep`, `restart`, `shutdown`, `signout`, `emptyrecyclebin`, `config`, `settings`, `scripts`, `terminal`, `clipboard`, `gallery`, `quit`, or a window action: `window-maximize`, `window-minimize`, `window-restore`, `window-close`, `window-ontop`, `window-left`, `window-right`, `window-top`, `window-bottom`, `window-left-third`, `window-center-third`, `window-right-third`, `window-center`, `window-almost-maximize`, `window-next-monitor`); or `script:<file name>` for a script in the scripts folder. |

The easiest way to get a `run` value: find the thing in the launcher and press Ctrl+Shift+C.

## `start_with_windows`

`true` starts MenYou when you sign in to Windows. Default: `false`. MenYou keeps a `MenYou` entry under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` in step with this key, for your Windows user only and without admin rights; it points at the `menyou.exe` that last applied the key. Task Manager's Startup apps page shows it: turning it off there is respected until you switch this key on again. In the settings app it is "Start MenYou with Windows" on the Bar page.

## `terminal`

The quick terminal: the command line `command:terminal` (and the launcher's "Quick terminal") starts. Default: empty, which means Windows Terminal (`wt.exe`) when it is installed, else PowerShell.

`command:terminal` starts the terminal when none of its windows is open, brings the latest one to the front when one is, and minimizes it when it is already in front. Give it keys with a shortcut:

```yaml
terminal: '"C:\Program Files\WezTerm\wezterm-gui.exe"'
shortcuts:
  - keys: ctrl+alt+enter
    run: command:terminal
```

Put the program in double quotes when its path has spaces; arguments follow it. Its windows are found by the program's file name, so name the program that owns the windows (`wezterm-gui.exe` rather than `wezterm.exe`). `wt.exe` finds Windows Terminal's windows.

## `theme`

A theme sets the bar's look in one key, and is a small file you can share. Default: none.

```yaml
theme: light
```

Built in: `glass` (Windows' dark glass), `solid` (your Windows accent colour), `light` (white glass with dark text) and `oled` (black). In the settings app, picking a theme clears your own `background`, `text` and `accent` so the theme shows; changing any of them there switches to Custom (no `theme`). Its "Saved looks" row saves the look shown as a theme file under a name of yours, deletes one, exports the look to a `.yaml` file to share, and imports such a file into the themes folder. Any other name is a file in the `themes` folder next to the config, such as `themes\sunset.yaml`:

```yaml
# yaml-language-server: $schema=../theme.schema.json
background:
  style: gradient
  color: '#FF7E5F'
  gradient_to: '#6A3093'
text: light
accent: '#FFD166'
```

A theme holds `background`, `text` and `accent`, written as under `bar`. Keys you set under `bar` in the config win over the theme's, one by one, so `theme: light` with `bar.background.color: '#FFFFFF'` keeps the light glass and only changes its colour. Saving a theme file applies it at once. To share a theme, send the file: on another PC it goes in the same folder.
