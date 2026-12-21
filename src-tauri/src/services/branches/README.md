# Branches

The branch list and everything about branches as a whole.

| File | What it does |
|---|---|
| `mod.rs` | The branches service: local and remote branches, tracking, merged-or-not; creating a branch. |
| `branching.rs` | Per-repository rules: default branch, naming, protected branches. |
| `nesting.rs` | Parent branches, to any depth. |
| `names.rs` | Which names a new branch can have, and the next free one. |
| `cleanup.rs` | Clean up: merged and stale branches, deleting and restoring them. |

Status: done. Its commands are in `commands/branches.rs`, the frontend's side is `src/viewmodels/branches.ts`.
