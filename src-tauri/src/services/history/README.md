# History

The commit graph and finding things in it.

| File | What it does |
|---|---|
| `graph.rs` | The commit log with its lanes, for the graph. |
| `find.rs` | Recent branches, tags, commit search, tracked files. |
| `numstat.rs` | Added and deleted lines per file. |

Status: done. Its commands are in `commands/history.rs`, the frontend's side is `src/viewmodels/history.ts`.
