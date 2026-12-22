# Sync

Keeping the repository and its remotes in step.

| File | What it does |
|---|---|
| `mod.rs` | The sync service: pull, update from the default branch, stashes. |
| `story.rs` | The commits only one side has, when a branch and its upstream went apart. |
| `autosync.rs` | Fetching without a click. |
| `watch.rs` | Watching the open repository for changes made in an IDE or terminal; only `.git` when the work tree is too big. |
| `look.rs` | Looking at the open repository again after a change, and telling the window which parts are different. |

Status: done. Its commands are in `commands/sync.rs`, the frontend's side is `src/viewmodels/sync.ts`.
