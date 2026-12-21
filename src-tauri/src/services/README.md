# Services

The actual work, one folder per group. The same groups as `src/gateway/` and `src/viewmodels/` in the frontend.

```
command → service ──→ core/ (git, the repository's context and state)
              └─────→ later: the store (app.db, cache.db)
```

A service:
- runs git through a `RepoCtx` (`ctx.run(...)`), never with a bare path;
- keeps no process-wide statics (see below);
- calls another group's service when it needs it.

Most groups are functions that take a `&RepoCtx`. State goes in one of two places:
- what belongs to the app's config folder or to the window gets a struct in `AppServices` (`mod.rs`), like `queue/`;
- what the group remembers while it works on repositories (caches, locks) is a struct of its own that it gets from the context, `ctx.shared::<Remembered>()` (`core/shared.rs`), like `undo/`. The app's contexts all share it; a test's context has its own.

| Folder | Status |
|---|---|
| `tags/` | done: the template |
| `worktrees/` | done |
| `queue/` | done: a group with state (its config folder, in `AppServices`) |
| `accounts/` | done: a group with state, like `queue/` |
| `undo/` | done: a group with state (what runs now, in `core/shared.rs`) |
| `history/` | done: remembers its graph walks in `core/shared.rs` |
| `branches/` | done |
| `rewrite/` | done |
| `sync/` | done: the watcher in `AppServices`, the fetch lock in `core/shared.rs` |
| `changes/` | done |
| `forge/` | done: host rules, tokens and HTTP connections in `core/shared.rs` |
| `repositories/` | done: the list is `Repositories` in `AppServices` |
| `app/` | moved here and on `RepoCtx`; still reached by their old names (see `lib.rs`) |
