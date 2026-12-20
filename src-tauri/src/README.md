# Backend

The Rust side of Git Manager. The frontend asks, this answers.

```
Frontend ══ IPC ══ commands/ → services/ → core/ ══ git
                                  ↓
                        (later: app.db, cache.db)
```

| Folder | What lives there |
|---|---|
| `commands/` | What the frontend can call. One file per group, each command a few lines that hand the work to a service. |
| `services/` | The actual work, one folder per group. The same groups as `src/gateway/` and `src/viewmodels/` in the frontend. |
| `core/` | What every service stands on: running git, a repository's context and state, the log, masking secrets. |
| `checks/` | Tests that guard the whole backend, and `--bench`. |

`lib.rs` starts the app: it registers the services and the commands. Until every group is converted it still holds the commands of the groups that are not (backend rework in `PLAN.md`).

Each folder has its own README.
