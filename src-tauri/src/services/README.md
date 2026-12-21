# Services

The actual work, one folder per group. The same groups as `src/gateway/` and `src/viewmodels/` in the frontend.

```
command → service ──→ core/ (git, the repository's context and state)
              └─────→ later: the store (app.db, cache.db)
```

A service:
- runs git through a `RepoCtx` (`ctx.run(...)`), never with a bare path;
- keeps no process-wide statics: state it needs lives in `AppServices` (`mod.rs`);
- calls another group's service when it needs it.

A group with no state is a module of functions that take a `&RepoCtx`. A group with state gets a struct in `AppServices`.

| Folder | Status |
|---|---|
| `tags/` | done: the template |
| `worktrees/` | done |
| `queue/` | done: a group with state (its config folder, in `AppServices`) |
| `accounts/` | done: a group with state, like `queue/` |
| `repositories/`, `branches/`, `history/`, `changes/`, `rewrite/`, `undo/`, `sync/`, `forge/`, `app/` | moved here, not converted yet: still functions on paths, reached by their old names (see `lib.rs`) |
