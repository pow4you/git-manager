# Changes

The uncommitted changes, and turning them into commits.

| File | What it does |
|---|---|
| `mod.rs` | The changes service: status, diffs, staging files and lines. |
| `bounded.rs` | Diffs of files, cut to what a screen can take. |
| `reading.rs` | Reads a diff: the files, and which definitions the changed lines belong to. |
| `symbols.rs` | Named definitions in a file (functions, classes, …). |
| `facts.rs` | What changed inside a definition. |
| `receipt.rs` | What looks off about what is staged. |
| `discard.rs` | Discarding changes into the Archive, and what that would do. |
| `engine/` | The commit engine behind Suggest and Suggest split: units, renames, evidence, split, placement, messages, execute. |

**One writer for commit messages.** `engine/messages.rs` writes every suggested message: Suggest, the split sheet, and any commit without a summary (Commit, Later, Confirm in the sheet). What was typed stays: with only a description typed, only the summary is written (`complete`). A new place that needs one calls it too, it never builds its own text. (Merge commits have git's own wording, in `rewrite/merge.rs`.)

**One writer for planned commits.** `engine/execute.rs` puts commits that were written in memory on their branches (`land`): the undo entry first, then the refs in one transaction, then the work tree. Confirm, a queued plan (`draft` now, `apply_drafted` when it is due) and the resplit board go through it.

Status: done. Its commands are in `commands/changes.rs`, the frontend's side is `src/viewmodels/changes.ts`.
