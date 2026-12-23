# Gateway

The only door to the backend. Typed commands and events, nothing else.

```
View → View-model → Stores
           ↓
        Gateway ══ IPC ══ Rust backend
```

- Calls `invoke`, `listen` and the Tauri plugins (opener, dialog, window drop). Nothing else in `src/` does.
- No state, no caching, no formatting. It passes arguments in and results out.
- Only its own group's view-model calls a file here.

One file per backend group (the command areas in the class diagram):

| File | Commands |
|---|---|
| `repositories.ts` | repo list, new, clone, publish |
| `branches.ts` | branches, parents, naming, Clean up |
| `history.ts` | graph pages, marks on commits, commit detail, search |
| `changes.ts` | status, diffs, staging, commit, commit plan |
| `rewrite.ts` | move, copy, revert, reset, reshape, resplit, merge, redate, operation bar |
| `undo.ts` | undo, redo, archive, timeline, lost commits |
| `sync.ts` | fetch, pull, update from, stash, watcher |
| `tags.ts` | tags, local and remote |
| `remotes.ts` | remotes: list, main one, remove |
| `worktrees.ts` | worktrees |
| `runs.ts` | a command on a commit or several, bisect |
| `stacks.ts` | stacks: trial rebase, sync, stacked requests |
| `queue.ts` | timed pushes and commits |
| `forge.ts` | requests, pipelines, releases, avatars, author logins |
| `accounts.ts` | profiles |
| `app.ts` | settings, IDE, updates, git log, feedback |
| `platform.ts` | open URL, file picker, window drop |

`saved.ts` has the types for reads that are saved between runs of the app: the answer with its version, what a look at the repository found, and the `state-changed` event.

Each file exports its types and one object of calls (`tagsApi`, `branchesApi`, ...). Dates and error text are in `src/format.ts`, which views may import.

`src/api.ts` re-exports these while views and stores still import it. It goes when the last group has moved. `src/layerRules.test.ts` counts what still goes around the layers.
