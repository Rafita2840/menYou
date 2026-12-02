# Working on MenYou

MenYou is a native Rust taskbar replacement and launcher for Windows 11. Read these before any task:

1. `docs/DECISIONS.md`: what is decided. Never contradict it; don't implement anything marked Pending.
2. `docs/ARCHITECTURE.md`: crates, threads, Windows APIs and budgets.
3. `docs/CONFIG.md`: the config schema.
4. `tasks/`: task specs; each matches a GitHub issue with the same number.

## Rules

- **Ask, don't invent.** If the docs or issue don't answer a question that changes behaviour, looks, config keys or dependencies, ask in the issue with a comment starting `QUESTION:` and the `needs-decision` label.
- **Budget.** Runtime pull requests state measured idle memory and CPU.
- **No polling** where Windows has an event; **no per-frame work** for animation.
- **No heavy dependencies** without an issue.
- **The taskbar always comes back** (D2).
- **Scope.** Do only what the issue lists as in scope.
- **Done means:** CI green (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, release build), tests for pure logic, docs updated.
