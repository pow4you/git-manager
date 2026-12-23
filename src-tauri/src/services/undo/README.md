# Undo

Taking things back.

| File | What it does |
|---|---|
| `mod.rs` | The undo service: the undo and redo log. |
| `archive.rs` | What deleting would otherwise lose, kept and restorable. |
| `lost.rs` | Commits and stashes that nothing shows any more, found again. |
| `timeline/mod.rs` | The timeline: the log of what the repository was like after every operation. Change IDs are followed from here (`history/versions/follow.rs`). |
| `timeline/snapshot.rs` | Snapshots of uncommitted work, made in a private index. |
| `timeline/recorder.rs` | Notices what happens between the app's operations. |
| `timeline/restore.rs` | What a moment was like, and going back to it. |

Status: done. Its commands are in `commands/undo.rs`, the frontend's side is `src/viewmodels/undo.ts`.
