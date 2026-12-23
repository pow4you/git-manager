# History

The commit graph and finding things in it.

| File | What it does |
|---|---|
| `graph.rs` | The commit log with its lanes, for the graph. |
| `graph/scope.rs` | Which branches the graph shows: not the hidden ones, or only this branch and what it was made from. |
| `graph/then.rs` | The graph as it was at a moment of the timeline. |
| `graph/saved_walk.rs` | The newest commits of the graph in `cache.db`, so it is there when a repository opens. |
| `marks.rs` | Commits of this branch that are not pushed, landed, or were rewritten. |
| `find.rs` | Recent branches, tags, commit search, tracked files. |
| `missing.rs` | File contents a partial clone lacks: counted, and fetched in one go. |
| `numstat.rs` | Added and deleted lines per file. |

Status: done. Its commands are in `commands/history.rs`, the frontend's side is `src/viewmodels/history.ts`.
