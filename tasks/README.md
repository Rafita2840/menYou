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
