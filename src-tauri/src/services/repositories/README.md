# Repositories

The repository switcher's list, making new repositories, cloning (also partial clones), and the host's repositories for the clone and publish dialogs.

| File | What it does |
|---|---|
| `mod.rs` | `Repositories`: the list in the switcher (in `app.db`), and making, cloning and adding repositories to it. |
| `cloning.rs` | Clones that hold less than the whole repository, and finishing them later. |
| `details.rs` | What the switcher shows of each repository: where it is published, its owner, contributors and last change. |
| `health.rs` | Size, shape and upkeep of the open repository, and `git maintenance`. |
| `hub.rs` | The host's repositories, making, cloning and publishing them, and profile pictures (kept in `cache.db` for a week). |

Status: done. Its commands are in `commands/repositories.rs`, the frontend's side is `src/viewmodels/repositories.ts`.
