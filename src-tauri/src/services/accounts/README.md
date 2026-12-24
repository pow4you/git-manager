# Accounts

Who you are when you commit and push.

| File | What it does |
|---|---|
| `mod.rs` | The accounts service: `Accounts` is the saved profiles (name, email, a login), in `app.db`. Which profile a repository uses is read from and written to its own git config, through its `&RepoCtx`. |
| `platforms.rs` | GitHub, GitLab, Bitbucket, Azure DevOps, Codeberg and Gitea: where they sign in, and the app's client ID there. |
| `oauth.rs` | Signing in in the browser: with a code (GitHub) or by the browser coming back (the others). |
| `keep.rs` | Keeping sign-ins in git's credential helper, and renewing the ones that run out before git uses them. |
| `sign_in.rs` | Signing in with an access token or through Git Credential Manager, and the checks on logins and hosts. |
| `problem.rs` | Why a sign-in failed, as a code the page has words and a button for. |

The app keeps one `Accounts` in `AppServices`. Changes to the list wait for each other, so none is lost.

Status: done. Its commands are in `commands/accounts.rs`, the frontend's side is `src/viewmodels/accounts.ts`.
