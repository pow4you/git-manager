# Repositories

The repository switcher's list, making new repositories, cloning (also partial clones), and the host's repositories for the clone and publish dialogs.

| File | What it does |
|---|---|
| `repos.rs` | The list of repositories in the switcher. |
| `cloning.rs` | Clones that hold less than the whole repository, and finishing them later. |
| `hub.rs` | The host's repositories, making, cloning and publishing them, and profile pictures. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::repos`), set up in `lib.rs`. The frontend's side is `src/viewmodels/repositories.ts`.
