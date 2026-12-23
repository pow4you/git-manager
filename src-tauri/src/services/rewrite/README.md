# Rewrite

Changing commits that already exist.

| File | What it does |
|---|---|
| `reshape.rs` | Reorder, reword, squash, split, drop; and the operation in progress. |
| `resplit.rs` | Copy a branch's commits onto several new branches: what the board loads and checks. The commit engine's executor (`changes/engine/execute.rs`) moves the branches. |
| `in_memory.rs` | Picking and merging commits in memory, for everything that writes commits without the work tree. |
| `merge.rs` | Merging a branch into another. |
| `redate.rs` | Spreading commit dates. |
| `commits.rs` | Acting on single commits and branches: new, rename, delete, move, copy, revert, reset. |
| `precheck.rs` | Conflict check before acting, in memory. |
| `radar.rs` | Which other branches would conflict with the checked-out one. |
| `receipt.rs` | What a rebase or reshape would rewrite, and what keeps the old commits. |
| `recordings.rs` | Conflicts resolved from a recording (`git rerere`, on for every git command of the app): which files of a step, undoing one, listing and deleting recordings. |
| `patches.rs` | Old and new commits compared after a rewrite (`git range-diff`). |
| `restore_version.rs` | Bringing an older version of a change back, all of it or some files. |
| `detached.rs` | Keeping work done on a detached HEAD. |

Status: done. Its commands are in `commands/rewrite.rs`, the frontend's side is `src/viewmodels/rewrite.ts`.
