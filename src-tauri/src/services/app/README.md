# App

The app itself, not a repository.

| File | What it does |
|---|---|
| `mod.rs` | `Application`: the app's own files in its config dir, and what it says about itself. |
| `settings.rs` | Settings. |
| `ide.rs` | Finding IDEs and opening files in them. |
| `updates.rs` | Whether git and Git Credential Manager are installed and current. |
| `feedback.rs` | Feedback, bug and crash reports. |
| `titlebar.rs` | The title bar's colors. |

Status: done. Its commands are in `commands/app.rs`, the frontend's side is `src/viewmodels/app.ts`.
