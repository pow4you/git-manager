# History

The commit graph and finding things in it.

| File | What it does |
|---|---|
| `graph.rs` | The commit log with its lanes, for the graph. |
| `find.rs` | Recent branches, tags, commit search, tracked files. |
| `numstat.rs` | Added and deleted lines per file. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::graph`), set up in `lib.rs`. The frontend's side is `src/viewmodels/history.ts`.
