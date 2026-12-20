# Tags

Creating, pushing and deleting tags, and which tags each remote has.

| File | What it does |
|---|---|
| `mod.rs` | The tags service: every function takes a `&RepoCtx`. |

Status: done, the template for the other groups. Its commands are in `commands/tags.rs`, the frontend's side is `src/viewmodels/tags.ts`. The remotes' answer is kept in `.git/git-manager/remote-tags.json` until the store comes (step 4).
