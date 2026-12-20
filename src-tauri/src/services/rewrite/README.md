# Rewrite

Changing commits that already exist.

| File | What it does |
|---|---|
| `reshape.rs` | Reorder, reword, squash, split, drop; and the operation in progress. |
| `resplit.rs` | Copy a branch's commits onto several new branches. |
| `merge.rs` | Merging a branch into another. |
| `redate.rs` | Spreading commit dates. |
| `commits.rs` | Acting on single commits and branches: new, rename, delete, move, copy, revert, reset. |
| `precheck.rs` | Conflict check before acting, in memory. |
| `detached.rs` | Keeping work done on a detached HEAD. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::reshape`), set up in `lib.rs`. The frontend's side is `src/viewmodels/rewrite.ts`.
