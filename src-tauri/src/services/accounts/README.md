# Accounts

Who you are when you commit and push.

| File | What it does |
|---|---|
| `mod.rs` | The accounts service: `Accounts` is the saved profiles (name, email, a login) in one config folder (`profiles.json`). Which profile a repository uses is read from and written to its own git config, through its `&RepoCtx`. |
| `sign_in.rs` | Signing in to a GitHub or GitLab account through Git Credential Manager, and the checks on logins and hosts. |

The app keeps one `Accounts` in `AppServices`. Changes to the list wait for each other, so none is lost.

Status: done. Its commands are in `commands/accounts.rs`, the frontend's side is `src/viewmodels/accounts.ts`. `profiles.json` moves into the store in step 4.
