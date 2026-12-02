## What this changes

<!-- One change per pull request. What did you see before, and what now? -->

Closes #

## Screenshots or clip

<!-- For anything visible. Delete if not relevant. -->

## Resource budget

<!-- Required when runtime code changes: idle private working set (MB) and idle CPU (%) measured over 60 seconds, before and after. -->

| | Before | After |
|---|---|---|
| Idle private memory | | |
| Idle CPU | | |

## Checklist

- [ ] `cargo fmt --all --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes, with tests for new pure logic
- [ ] Docs updated (`docs/DECISIONS.md`, `docs/ARCHITECTURE.md`, `docs/CONFIG.md`) where this changes them
- [ ] If this hides Explorer's taskbar: it is restored on exit, on panic and after a kill
