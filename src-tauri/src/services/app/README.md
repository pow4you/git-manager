# App

The app itself, not a repository.

| File | What it does |
|---|---|
| `settings.rs` | Settings. |
| `ide.rs` | Finding IDEs and opening files in them. |
| `updates.rs` | Whether git and Git Credential Manager are installed and current. |
| `feedback.rs` | Feedback, bug and crash reports. |
| `titlebar.rs` | The title bar's colors. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::settings`), set up in `lib.rs`. The frontend's side is `src/viewmodels/app.ts`.
