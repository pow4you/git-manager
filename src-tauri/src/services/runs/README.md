# Runs

The repository's own test or build command, run on a commit without touching the work tree.

| File | What it does |
|---|---|
| `mod.rs` | Checks the commit out in the managed folder, runs the command, passes its output on, stops it. |
| `checks.rs` | Runs a command on several commits, some at the same time, and keeps the results in `cache.db`. |
| `bisect.rs` | Finds the first bad commit: git picks what to try (`rev-list --bisect-vars`), a command or the user marks it. |
| `lcov.rs` | Reads the LCOV file a command wrote: which definitions ran. |
| `coverage.rs` | Keeps that per test file in `cache.db`, for the commit split. |

**The managed folder.** One worktree per repository, detached, in the app's cache folder (`runs/<name>-<id>`). Files git ignores stay between runs, so packages are installed once; everything else is put back to the commit. One command at a time per repository. `services/worktrees/` leaves the folder out of its lists.

**Checks** are kept per commit, command and a fingerprint of the commit's lock files and the tool versions on this computer. Several at the same time need several folders: the managed one and up to three next to it.

**`{test}`** in a command stands for a test file: the command runs once for each, and only then is coverage kept, since a file for all tests does not say which test ran what.

Its commands are in `commands/runs.rs`, the frontend's side is `src/viewmodels/runs.ts`.
