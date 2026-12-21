# Changes

The uncommitted changes, and turning them into commits.

| File | What it does |
|---|---|
| `mod.rs` | The changes service: status, diffs, staging files and lines. |
| `suggest.rs` | Commit messages from the diff. |
| `symbols.rs` | Named definitions in a file (functions, classes, …). |
| `facts.rs` | What changed inside a definition. |
| `engine/` | The commit engine behind Suggest split: units, evidence, split, placement, messages, execute. |

Status: done. Its commands are in `commands/changes.rs`, the frontend's side is `src/viewmodels/changes.ts`.
