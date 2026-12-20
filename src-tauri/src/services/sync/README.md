# Sync

Keeping the repository and its remotes in step.

| File | What it does |
|---|---|
| `sync.rs` | Pull, update from the default branch, stashes. |
| `autosync.rs` | Fetching without a click. |
| `watch.rs` | Watching the open repository for changes made in an IDE or terminal. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::sync`), set up in `lib.rs`. The frontend's side is `src/viewmodels/sync.ts`.
