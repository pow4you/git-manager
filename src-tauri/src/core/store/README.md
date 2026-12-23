# Store

The app's two SQLite databases.

| Database | Where | What is in it |
|---|---|---|
| `app.db` | config folder | What you made: settings, repositories, profiles, the queue, the versions of your changes. |
| `cache.db` | cache folder | Copies of what git, GitHub, GitLab and the remotes said. Deleting it only makes the next start slower. |

| File | What it does |
|---|---|
| `mod.rs` | `Db`: opening a database, reading it, changing it. One change at a time, whole or not at all; reads never wait. |
| `app/001_first.sql`, `cache/001_first.sql` | The tables. A change to them is a new file (`002_...`), added to the list in `mod.rs`; released files stay as they are. |
| `import.rs` | Reads the JSON files from before `app.db`, once, and renames them to `.json.imported`. |
| `tests.rs` | Tests of the above. |

The SQL that reads and writes a table is in the service that owns it. Services get `app.db` when they are made (`Repositories::new(db, ..)`), and reach `cache.db` through the repository's context (`ctx.cache()`).
