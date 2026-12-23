# Changes

The uncommitted changes, and turning them into commits.

| File | What it does |
|---|---|
| `mod.rs` | The changes service: status, diffs, staging files and lines. |
| `bounded.rs` | Diffs of files, cut to what a screen can take. |
| `reading.rs` | Reads a diff: the files, and which definitions the changed lines belong to. |
| `symbols.rs` | Named definitions in a file (functions, classes, …). |
| `imports.rs` | What a file imports, and from which file. |
| `facts.rs` | What changed inside a definition. |
| `receipt.rs` | What looks off about what is staged. |
| `discard.rs` | Discarding changes into the Archive, and what that would do. |
| `engine/` | The commit engine behind Suggest and Suggest split: units, renames, evidence, history (`together.rs`), split, placement, messages, execute, and absorb. |

**One writer for commit messages.** `engine/messages.rs` writes every suggested message: Suggest, the split sheet, and any commit without a summary (Commit, Later, Confirm in the sheet). What was typed stays: with only a description typed, only the summary is written (`complete`). A new place that needs one calls it too, it never builds its own text. (Merge commits have git's own wording, in `rewrite/merge.rs`.)

**One writer for planned commits.** `engine/execute.rs` puts commits that were written in memory on their branches (`land`): the undo entry first, then the refs in one transaction, then the work tree. Confirm, a queued plan (`draft` now, `apply_drafted` when it is due), the resplit board and Absorb (`engine/absorb.rs`) go through it.

**Changing a rule of the split.** Links are found in `engine/evidence.rs` (strong) and `engine/together.rs` (weak), and used in `engine/split.rs`. Run `scripts/split-eval` before and after; a rule stays when the score rises and the fixture tests pass (`engine/trial.rs` does the scoring; the scores so far are in `PLAN.md`, M47). A new link gets its own `Why` and its `Rule` in `trial.rs`, so that its worth is printed.

Status: done. Its commands are in `commands/changes.rs`, the frontend's side is `src/viewmodels/changes.ts`.
