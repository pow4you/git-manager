# Commands

What the frontend can call (`invoke("create_tag", ...)` in `src/gateway/`). One file per group.

A command is a thin adapter, a few lines:
1. takes the arguments the frontend sends,
2. gets the repository's context from `AppServices`,
3. calls one service function off the main thread (`blocking`),
4. returns its result, or an error string the frontend shows.

No work of its own. `checks/layer_rules.rs` counts the commands that still do some.

Each group's file has a test that sends real IPC calls through Tauri's mock runtime (`testing` in `mod.rs`), so argument names and errors are checked as the frontend sees them.

| File | Status |
|---|---|
| `accounts.rs` | done |
| `branches.rs` | done |
| `changes.rs` | done |
| `forge.rs` | done |
| `history.rs` | done |
| `queue.rs` | done |
| `repositories.rs` | done |
| `rewrite.rs` | done |
| `sync.rs` | done |
| `tags.rs` | done |
| `undo.rs` | done |
| `worktrees.rs` | done |

The other groups' commands are here too, but some still do work that belongs in their service.
