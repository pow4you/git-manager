# Core

What every service stands on. No group of its own.

| File | What it does |
|---|---|
| `git.rs` | Runs the git program. The only place that starts git. Logs every call and keeps the last 1000 for the Git log panel. |
| `repo_ctx.rs` | A repository as the services see it: its path, the git runner, its git dir and state folder. `Contexts` keeps one per repository for the app. Tests can swap the runner. |
| `lanes.rs` | Whose turn it is in a repository: one change at a time, one fetch at a time, and a limit on how many git processes read it at once. Its worktrees share them. |
| `cpu.rs` | A few threads for heavy computing: the graph's layout, and reading code for commit suggestions. |
| `shared.rs` | What the services remember while the app runs (caches, locks), one struct per service, reached through a context. Replaces statics. |
| `store/` | The app's databases: `app.db` for what you made, `cache.db` for copies of what git, GitHub, GitLab and the remotes said. |
| `saved.rs` | Saved answers: what git last said about a repository, so it opens at once, each with a version that goes up when the answer changes. |
| `refs.rs` | One number that changes when a branch, tag, stash, HEAD, a worktree or the config does. While it is the same, a saved branch list still holds. |
| `touched.rs` | Tells when an action, a fetch or a push has ended, so that the repository is looked at again (`services/sync/look.rs`). |
| `repo_state.rs` | A repository's own state: the app's folder in `.git`, the checked-out branch, whether a rebase or merge is in progress. |
| `logging.rs` | The app's log files. |
| `redact.rs` | Masks tokens and passwords before anything is logged or shown. |
