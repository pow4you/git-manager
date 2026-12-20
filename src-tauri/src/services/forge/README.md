# Forge

GitHub and GitLab: what the app reads from the host behind a remote, and asks of it.

| File | What it does |
|---|---|
| `mod.rs` | The forge status of a repository. |
| `github.rs, gitlab.rs` | The two providers. |
| `http.rs` | One client per account, conditional requests, rate limits. |
| `auth.rs` | Sign-ins through Git Credential Manager. |
| `cache.rs` | The last good status on disk. |
| `requests.rs` | Pull and merge requests. |
| `pipelines.rs` | Pipelines and workflows. |
| `releases.rs` | Releases and their files. |
| `authors.rs` | Logins for commit authors, for the pictures in the graph. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::mod`), set up in `lib.rs`. The frontend's side is `src/viewmodels/forge.ts`.
