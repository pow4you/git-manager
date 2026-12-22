# Remotes

The remotes of a repository (`git remote`): which one is the main one, choosing another, and removing one.

The main remote is the one whose forge the app shows (requests, pipelines, releases), whose `HEAD` names the default branch, and where a branch without an upstream is pushed. It is git's own `checkout.defaultRemote` when that is set, else `origin`, else the first by name.

| File | What it does |
|---|---|
| `mod.rs` | All of it. |

Status: done. Its commands are in `commands/remotes.rs`, the frontend's side is `src/viewmodels/remotes.ts`.
