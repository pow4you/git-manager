# Services

The actual work, one folder per group. The same groups as `src/gateway/` and `src/viewmodels/` in the frontend.

```
command → service ──→ core/ (git, the repository's context and state)
              └─────→ core/store/ (app.db, cache.db)
```

A service:
- runs git through a `RepoCtx` (`ctx.run(...)`), never with a bare path;
- takes the repository's write lane on the first line of anything that changes it: `let _lane = ctx.write_lane();`. A change outside it fails in the tests. Fetches and pushes take long, so they stay outside it: fetch first, then take the lane;
- does heavy computing in `ctx.compute(...)`;
- keeps no process-wide statics (see below);
- keeps its data in the store: `app.db` for what the user made, `ctx.cache()` for copies;
- calls another group's service when it needs it.

Most groups are functions that take a `&RepoCtx`. State goes in one of two places:
- what is the app's own data or belongs to the window gets a struct in `AppServices` (`mod.rs`), like `queue/`;
- what the group remembers while it works on repositories (caches, locks) is a struct of its own that it gets from the context, `ctx.shared::<Remembered>()` (`core/shared.rs`), like `undo/`. The app's contexts all share it; a test's context has its own.

| Folder | Status |
|---|---|
| `tags/` | done: the template |
| `worktrees/` | done |
| `queue/` | done: a group with state (its table in `app.db`, in `AppServices`) |
| `accounts/` | done: a group with state, like `queue/` |
| `undo/` | done: a group with state (what runs now, in `core/shared.rs`) |
| `history/` | done: remembers its graph walks in `core/shared.rs` |
| `branches/` | done |
| `rewrite/` | done |
| `sync/` | done: the watcher in `AppServices`; fetches take the repository's fetch lane |
| `changes/` | done |
| `forge/` | done: host rules, tokens and HTTP connections in `core/shared.rs` |
| `remotes/` | done |
| `repositories/` | done: the list is `Repositories` in `AppServices` |
| `runs/` | done: what runs now in `core/shared.rs`, coverage in `cache.db` |
| `stacks/` | done: what earlier trials found in `core/shared.rs` |
| `app/` | done: `Application` in `AppServices` has the settings and the config folder |
