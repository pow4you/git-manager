# View-models

One per group of backend functions. The same groups as `src/gateway/`.

A view-model:
- asks its stores first, and calls its gateway file only when the stores don't hold the answer;
- writes what comes back into its stores;
- gives views state (read-only) and commands (`show(row)`, `merge(...)`);
- formats for display (dates, `t()`) and turns errors into messages.

It may read any store but writes only its own (table below). It never imports a `.vue` file.

| View-model | Writes stores |
|---|---|
| `repositories.ts` | `repos`, `repoPicker`, `thisClone`, `fileDrop` |
| `branches.ts` | `repo` (branch part), `branches`, `picker` |
| `history.ts` | `history`, `graphSearch`, `search`, `graphColumns`, graph part of `repo` (rows, folds, hidden branches, only this branch) |
| `changes.ts` | `changes`, `commitPlan`, `fileTree` |
| `rewrite.ts` | operation part of `repo` (`op`, `busy`) |
| `undo.ts` | `archive` |
| `sync.ts` | `repo` (status, stashes, `loading`, `fetching`, `version`, `checked`) |
| `tags.ts` | `tags` |
| `remotes.ts` | none: a remote's menu asks when it opens |
| `worktrees.ts` | `worktrees` |
| `runs.ts` | `runs` (the bisect under way); a run belongs to its dialog |
| `stacks.ts` | `stacks` |
| `queue.ts` | `queue` |
| `forge.ts` | `forge`, `forgeWork`, `releaseFiles`, `authors`, and the takers in `fileDrop` |
| `accounts.ts` | `profiles` |
| `work.ts` | `work`: the work the user waits for, for the progress bar; the others wrap what takes long in `useWorkVM().during(kind, action)` |
| `app.ts` | `settings`, `settingsForm`, `updates`, `gitLog`, `feedback` |

Any view-model may write the UI stores: `dialogs`, `menu`, `ui`, `notices`, `sidebar`, `sidebarSections`. Views, dialog state and menus may read them too (no backend group owns them); every other store they reach through its view-model. `src/layerRules.test.ts` keeps both.

The dialogs' own `.ts` files (`components/dialogs/*/merge.ts` and the like) stay as screen state. They call a view-model here instead of `api`.

Each one is a Pinia setup store: `export const useTagsVM = defineStore("tagsVM", () => { ... })`. `tags.ts` is the template.

A view-model may have parts, read as `useAppVM().form` or `useBranchesVM().picker`. A big part lives in its own file next to it (`branchPicker.ts`), a plain function the view-model calls once; it is not a store of its own. `downloads.ts` asks before a read that needs missing file contents, and runs it again with a yes. `timeline.ts` is the timeline's part of `undo.ts`, `changeIds.ts` the change IDs' part of `history.ts`. `stageDrafts.ts` keeps the commit message of each stage, so staging the same files again brings the text back.

A view-model may call `src/gateway/platform.ts` (URLs, pickers) besides its own gateway file. It reaches another group through that group's view-model (worktrees calls `useAppVM().openInIde`), or that group's store while it has none.

No action asks for a reload. The backend looks at the repository again after everything the app did, and when an IDE or a terminal changed something, and sends `state-changed` with the version of each part. `sync.ts` loads the parts that are another version than the one on screen (`shownState.ts` knows which), each through the view-model that owns it (`loadBranchInfo`, `loadGraphPage`, `loadStatus`, `loadOperationState`), and shows them together. While a dialog is open or an action runs, that waits.

- Something needs the new state right after an action (selecting the new commit): `await useSyncVM().settled()`.
- Asking git about everything: `useSyncVM().refresh()`. Only for opening a repository, focus and Sync. With `{ saved: true }` what the last run of the app saw shows first.
- A list that is not saved (worktrees, tags on the remotes, the Archive) watches `repo.checked`, an open diff `repo.version`.
