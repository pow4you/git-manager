# App

The app itself, not a repository.

| File | What it does |
|---|---|
| `mod.rs` | `Application`: the settings, the app's own files in its config folder (logs, crash files), and what it says about itself. |
| `settings.rs` | Settings, in `app.db`. |
| `system.rs` | The system's own accessibility settings, for Settings › Accessibility to follow. |
| `ide.rs` | Finding IDEs and opening files in them. |
| `open.rs` | Opening a terminal or the file manager at a path. |
| `updates.rs` | Whether git and Git Credential Manager are installed and current. The newest versions are kept in `cache.db` for six hours. |
| `feedback.rs` | Feedback, bug and crash reports. |
| `titlebar.rs` | The title bar's colors. |

Status: done. Its commands are in `commands/app.rs`, the frontend's side is `src/viewmodels/app.ts`.
