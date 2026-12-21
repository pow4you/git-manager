# Undo

Taking things back.

| File | What it does |
|---|---|
| `mod.rs` | The undo service: the undo and redo log. |
| `archive.rs` | What deleting would otherwise lose, kept and restorable. |

Status: done. Its commands are in `commands/undo.rs`, the frontend's side is `src/viewmodels/undo.ts`.
