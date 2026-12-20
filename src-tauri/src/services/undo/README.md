# Undo

Taking things back.

| File | What it does |
|---|---|
| `undo.rs` | The undo and redo log. |
| `archive.rs` | What deleting would otherwise lose, kept and restorable. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::undo`), set up in `lib.rs`. The frontend's side is `src/viewmodels/undo.ts`.
