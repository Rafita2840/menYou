# Tasks

Each task has a spec here and a GitHub issue with the same number. Specs say what is in scope, what is out, and how to tell it's done.

| # | Task | Phase | Area | Depends on |
|---|---|---|---|---|
| T01 | Repository setup: community files, CI, workspace skeleton | 0 | infra | — |
| T02 | Spike: register an app bar on each monitor | 0 | bar | T01 |
| T03 | Spike: hide and restore Explorer's taskbar, including after a kill and an Explorer restart | 0 | bar | T02 |
| T04 | Spike: one Composition window with acrylic glass | 0 | render | T01 |
| T05 | Config loading from disk with live reload and a generated JSON Schema | 0 | config | T01 |
| T06 | Logging to `%LOCALAPPDATA%\menyou\logs` | 0 | infra | T01 |
| T07 | Perf script: idle private working set and CPU over 60 s | 0 | infra | T01 |
| T08 | Phase 0 gate: empty bar on every monitor under 15 MB idle | 0 | infra | T02–T07 |
