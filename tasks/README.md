# Tasks

Each task has a spec here and a GitHub issue (linked in the table). Specs say what is in scope, what is out, and how to tell it's done.

| # | Task | Phase | Area | Depends on |
|---|---|---|---|---|
| [T01](https://github.com/Rafita2840/menYou/pull/1) | Repository setup: community files, CI, workspace skeleton | 0 | infra | — |
| [T02](https://github.com/Rafita2840/menYou/issues/4) | Spike: register an app bar on each monitor | 0 | bar | [T01](https://github.com/Rafita2840/menYou/pull/1) |
| [T03](https://github.com/Rafita2840/menYou/issues/5) | Spike: hide and restore Explorer's taskbar, including after a kill and an Explorer restart | 0 | bar | [T02](https://github.com/Rafita2840/menYou/issues/4) |
| [T04](https://github.com/Rafita2840/menYou/issues/6) | Spike: one Composition window with acrylic glass | 0 | render | [T01](https://github.com/Rafita2840/menYou/pull/1) |
| [T05](https://github.com/Rafita2840/menYou/issues/7) | Config loading from disk with live reload and a generated JSON Schema | 0 | config | [T01](https://github.com/Rafita2840/menYou/pull/1) |
| [T06](https://github.com/Rafita2840/menYou/issues/8) | Logging to `%LOCALAPPDATA%\menyou\logs` | 0 | infra | [T01](https://github.com/Rafita2840/menYou/pull/1) |
| [T07](https://github.com/Rafita2840/menYou/issues/9) | Perf script: idle private working set and CPU over 60 s | 0 | infra | [T01](https://github.com/Rafita2840/menYou/pull/1) |
| [T08](https://github.com/Rafita2840/menYou/issues/10) | Phase 0 gate: empty bar on every monitor under 15 MB idle | 0 | infra | T02–T07 |
| [T09](https://github.com/Rafita2840/menYou/issues/18) | Draw icons and text on the bar | 1 | render | [T04](https://github.com/Rafita2840/menYou/issues/6) |
| [T10](https://github.com/Rafita2840/menYou/issues/19) | Running apps, grouped by app, with active and flashing states | 1 | bar | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T11](https://github.com/Rafita2840/menYou/issues/20) | Pinned apps in the config, launching, right-click menu | 1 | bar | [T10](https://github.com/Rafita2840/menYou/issues/19) |
| [T12](https://github.com/Rafita2840/menYou/issues/21) | Start button | 1 | bar | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T13](https://github.com/Rafita2840/menYou/issues/22) | Clock | 1 | bar | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T14](https://github.com/Rafita2840/menYou/issues/23) | System tray through MenYou's own Explorer hook (D11) | 1 | tray | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T15](https://github.com/Rafita2840/menYou/issues/24) | Phase 1 gate: full bar under 30 MB idle | 1 | infra | T09–T14 |
| [T16](https://github.com/Rafita2840/menYou/issues/27) | Launcher window | 2 | launcher | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T17](https://github.com/Rafita2840/menYou/issues/28) | Installed apps in the launcher | 2 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T18](https://github.com/Rafita2840/menYou/issues/29) | Fuzzy search and history | 2 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T19](https://github.com/Rafita2840/menYou/issues/30) | Settings pages and commands | 2 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T20](https://github.com/Rafita2840/menYou/issues/31) | Script commands | 2 | extensions | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T21](https://github.com/Rafita2840/menYou/issues/32) | Global shortcuts | 2 | launcher | T17, T19, T20 |
| [T22](https://github.com/Rafita2840/menYou/issues/33) | Phase 2 gate: v0.1 under 30 MB idle | 2 | infra | T16–T21 |
| [T23](https://github.com/Rafita2840/menYou/issues/38) | Bar background styles: glass, solid, gradient, transparent | 3 | bar | [T04](https://github.com/Rafita2840/menYou/issues/6), [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T24](https://github.com/Rafita2840/menYou/issues/39) | Pick a window when an app has several | 3 | bar | [T10](https://github.com/Rafita2840/menYou/issues/19) |
| [T25](https://github.com/Rafita2840/menYou/issues/40) | Hover thumbnails | 3 | bar | [T24](https://github.com/Rafita2840/menYou/issues/39) |
| [T26](https://github.com/Rafita2840/menYou/issues/41) | Settings app | 3 | settings | D13 |
| [T27](https://github.com/Rafita2840/menYou/issues/42) | Spike: answer Windows' "where is this window's button" question | 3 | bar | [T10](https://github.com/Rafita2840/menYou/issues/19) |
| [T28](https://github.com/Rafita2840/menYou/issues/43) | Minimize and restore animations from MenYou's buttons | 3 | bar | [T27](https://github.com/Rafita2840/menYou/issues/42) |
| [T29](https://github.com/Rafita2840/menYou/issues/44) | Shared themes | 3 | config | [T23](https://github.com/Rafita2840/menYou/issues/38) |
| [T30](https://github.com/Rafita2840/menYou/issues/45) | Quick terminal | 3 | launcher | [T21](https://github.com/Rafita2840/menYou/issues/32) |
| [T31](https://github.com/Rafita2840/menYou/issues/46) | Publish on winget | 3 | infra | T23–T30 |
| [T32](https://github.com/Rafita2840/menYou/issues/47) | Phase 3 gate: v0.3 under 30 MB idle | 3 | infra | T23–T31 |
| [T33](https://github.com/Rafita2840/menYou/issues/54) | Start with Windows | 4 | config | — |
| [T34](https://github.com/Rafita2840/menYou/issues/55) | Taskbar comes back with auto-hide on after a shutdown (bug) | 4 | bar | [T03](https://github.com/Rafita2840/menYou/issues/5) |
| [T35](https://github.com/Rafita2840/menYou/issues/56) | Calculator in the launcher | 4 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T36](https://github.com/Rafita2840/menYou/issues/57) | File search in the launcher | 4 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T37](https://github.com/Rafita2840/menYou/issues/58) | Clipboard history | 4 | launcher | [T16](https://github.com/Rafita2840/menYou/issues/27) |
| [T38](https://github.com/Rafita2840/menYou/issues/59) | Window actions | 4 | launcher | [T19](https://github.com/Rafita2840/menYou/issues/30) |
| [T39](https://github.com/Rafita2840/menYou/issues/60) | Scroll on the bar to switch virtual desktops | 4 | bar | [T09](https://github.com/Rafita2840/menYou/issues/18) |
| [T40](https://github.com/Rafita2840/menYou/issues/61) | Script command gallery | 4 | extensions | [T20](https://github.com/Rafita2840/menYou/issues/31) |
| [T41](https://github.com/Rafita2840/menYou/issues/62) | Decide on WASM plugins (D14) | 4 | extensions | — |
| [T42](https://github.com/Rafita2840/menYou/issues/63) | Phase 4 gate: under 30 MB idle | 4 | infra | T33–T40 |
