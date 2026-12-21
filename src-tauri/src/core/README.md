# Core

What every service stands on. No group of its own.

| File | What it does |
|---|---|
| `git.rs` | Runs the git program. The only place that starts git. Logs every call and keeps the last 1000 for the Git log panel. |
| `repo_ctx.rs` | A repository as the services see it: its path, the git runner, its git dir and state folder. `Contexts` keeps one per repository for the app. Tests can swap the runner. |
| `shared.rs` | What the services remember while the app runs (caches, locks), one struct per service, reached through a context. Replaces statics. |
| `store/` | The app's databases: `app.db` for what you made, `cache.db` for copies of what GitHub, GitLab and the remotes said. |
| `repo_state.rs` | A repository's own state: the app's folder in `.git`, the checked-out branch, whether a rebase or merge is in progress. |
| `logging.rs` | The app's log files. |
| `redact.rs` | Masks tokens and passwords before anything is logged or shown. |
