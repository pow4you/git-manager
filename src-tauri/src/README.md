# Backend

The Rust side of Git Manager. The frontend asks, this answers.

```
Frontend ══ IPC ══ commands/ → services/ → core/ ══ git
                                  ↓
                              app.db, cache.db
```

| Folder | What lives there |
|---|---|
| `commands/` | What the frontend can call. One file per group, each command a few lines that hand the work to a service. |
| `services/` | The actual work, one folder per group. The same groups as `src/gateway/` and `src/viewmodels/` in the frontend. |
| `core/` | What every service stands on: running git, a repository's context and state, the databases, the log, masking secrets. |
| `checks/` | Tests that guard the whole backend, and `--bench`. |

`lib.rs` starts the app: it registers the services and the commands.

## Never rely on git's wording

Git translates its messages into the user's language and rewords them between versions, so the code
never decides anything on them. Use exit codes, ids, `--porcelain`, `--format` or `-z`.

A few things git says only in words, such as why a push was refused. `core/git.rs` asks git for
English, so those are matched in English, and each is listed with its reason in `WORDING_ALLOWED`
in `checks/layer_rules.rs`. `cargo test` fails on any that is not.

Each folder has its own README.
