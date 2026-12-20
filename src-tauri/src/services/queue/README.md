# Queue

Work that runs later: pushes and commits queued for a set time, and drip-feed pushes (one commit of a branch at a time). Also runs headless from Task Scheduler while the app is closed.

| File | What it does |
|---|---|
| `mod.rs` | The queue service: a `Queue` is the queue in one config folder (`queue.json`). Adding to it reads the repository through its `&RepoCtx`; each item runs in a context for the repository it names. |

The app keeps one `Queue` in `AppServices`, in the app's config folder, the same folder the headless `--run-queue` mode uses. Tests give it a folder of their own and no Windows scheduled task.

Status: done. Its commands are in `commands/queue.rs`, the frontend's side is `src/viewmodels/queue.ts`. `queue.json` moves into the store in step 4.
