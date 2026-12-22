# Worktrees

More than one checked-out folder of the same repository.

| File | What it does |
|---|---|
| `mod.rs` | The worktrees service: listing, adding, removing and pruning worktrees. Every function takes a `&RepoCtx`. |

The folders commands run in (`services/runs/`) are worktrees too; the lists here leave them out.

Status: done. Its commands are in `commands/worktrees.rs`, the frontend's side is `src/viewmodels/worktrees.ts`. Merge, sync and undo ask it whether a branch is checked out in another worktree (`checked_out_elsewhere`).
