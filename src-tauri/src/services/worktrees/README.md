# Worktrees

More than one checked-out folder of the same repository.

| File | What it does |
|---|---|
| `worktrees.rs` | Listing, adding, removing and pruning worktrees. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::worktrees`), set up in `lib.rs`. The frontend's side is `src/viewmodels/worktrees.ts`.
