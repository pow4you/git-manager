# Changes

The uncommitted changes, and turning them into commits.

| File | What it does |
|---|---|
| `changes.rs` | Status, diffs, staging files and lines. |
| `suggest.rs` | Commit messages from the diff. |
| `symbols.rs` | Named definitions in a file (functions, classes, …). |
| `facts.rs` | What changed inside a definition. |
| `engine/` | The commit engine behind Suggest split: units, evidence, split, placement, messages, execute. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::changes`), set up in `lib.rs`. The frontend's side is `src/viewmodels/changes.ts`.
