# Sync

Keeping the repository and its remotes in step.

| File | What it does |
|---|---|
| `mod.rs` | The sync service: pull, update from the default branch, stashes. |
| `autosync.rs` | Fetching without a click. |
| `watch.rs` | Watching the open repository for changes made in an IDE or terminal. |

Status: done. Its commands are in `commands/sync.rs`, the frontend's side is `src/viewmodels/sync.ts`.
