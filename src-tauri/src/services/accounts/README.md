# Accounts

Who you are when you commit and push.

| File | What it does |
|---|---|
| `profiles.rs` | Profiles (name, email, a login) and which one a repository uses. |

Status: moved here, not converted yet. Its functions still take a path, and the rest of the backend reaches them by their old names (`crate::profiles`), set up in `lib.rs`. The frontend's side is `src/viewmodels/accounts.ts`.
