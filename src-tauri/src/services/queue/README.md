# Queue

Work that runs later: pushes and commits queued for a set time, and drip-feed pushes (one commit of a branch at a time). Also runs headless from Task Scheduler while the app is closed.

| File | What it does |
|---|---|
| `mod.rs` | The queue service: a `Queue` is the queue in `app.db`. Adding to it reads the repository through its `&RepoCtx`; each item runs in a context for the repository it names. |

The app keeps one `Queue` in `AppServices`. The headless `--run-queue` mode uses the same `app.db`; each change is one transaction, so an item never runs twice. Tests give it a database of their own and no Windows scheduled task.

A queued commit is a reviewed plan: the commit engine writes its commits when it is queued, a ref under `refs/git-manager/queue/` keeps them, and the engine's executor puts them on their branches when it is due.

Status: done. Its commands are in `commands/queue.rs`, the frontend's side is `src/viewmodels/queue.ts`.
