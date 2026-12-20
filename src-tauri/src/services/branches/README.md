# Branches

The branch list and everything about branches as a whole.

| File | What it does |
|---|---|
| `branches.rs` | Local and remote branches, tracking, merged-or-not. |
| `branching.rs` | Per-repository rules: default branch, naming, protected branches. |
| `nesting.rs` | Parent branches, to any depth. |
| `cleanup.rs` | Clean up: merged and stale branches, deleting and restoring them. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::branches`), set up in `lib.rs`. The frontend's side is `src/viewmodels/branches.ts`.
