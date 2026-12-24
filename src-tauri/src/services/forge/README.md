# Forge

GitHub and GitLab: what the app reads from the host behind a remote, and asks of it.

| File | What it does |
|---|---|
| `mod.rs` | The forge service: which host a remote is on, a repository's forge status and requests. |
| `github.rs, gitlab.rs` | The two providers. |
| `http.rs` | One client per account, conditional requests, rate limits. |
| `auth.rs` | The token of an account, from git's credential helper. Signing in is in `services/accounts`. |
| `cache.rs` | The last good status, in `cache.db`. |
| `outgoing.rs` | Pushing a branch, and what a push would send, before it does. |
| `secrets.rs` | Lines in a diff that look like credentials; values are masked. |
| `requests.rs` | Pull and merge requests. |
| `pipelines.rs` | Pipelines and workflows. |
| `releases.rs` | Releases and their files. |
| `authors.rs` | Accounts (host and login) of commit authors, for the pictures in the graph, kept in `cache.db`. |
| `owners.rs` | CODEOWNERS: who to ask for a review of the changed files. |

Status: done. Its commands are in `commands/forge.rs`, the frontend's side is `src/viewmodels/forge.ts`.
