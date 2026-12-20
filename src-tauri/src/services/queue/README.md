# Queue

Work that runs later: timed pushes and commits, drip-feed pushes. Also runs headless from Task Scheduler.

| File | What it does |
|---|---|
| `queue.rs` | The queue and running it. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::queue`), set up in `lib.rs`. The frontend's side is `src/viewmodels/queue.ts`.
