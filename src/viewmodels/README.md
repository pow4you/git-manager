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
| `repositories.ts` | `repos`, `thisClone` |
| `branches.ts` | `repo` (branch part), `branches`, `picker` |
| `history.ts` | `history`, `graphSearch`, `search`, `graphColumns`, graph part of `repo` (rows, folds) |
| `changes.ts` | `changes`, `commitPlan`, `fileTree` |
| `rewrite.ts` | operation part of `repo` (`op`, `busy`) |
| `undo.ts` | `archive` |
| `sync.ts` | `repo` (status, stashes, `loading`, `fetching`, `version`) |
| `tags.ts` | `tags` |
| `worktrees.ts` | `worktrees` |
| `queue.ts` | `queue` |
| `forge.ts` | `forge`, `forgeWork`, `releaseFiles`, `authors` |
| `accounts.ts` | `profiles` |
| `app.ts` | `settings`, `settingsForm`, `updates`, `gitLog`, `feedback` |

Any view-model may write the UI stores: `dialogs`, `menu`, `ui`, `notices`, `sidebar`, `sidebarSections`. Views, dialog state and menus may read them too (no backend group owns them); every other store they reach through its view-model. `src/layerRules.test.ts` keeps both.

The dialogs' own `.ts` files (`components/dialogs/*/merge.ts` and the like) stay as screen state. They call a view-model here instead of `api`.

Each one is a Pinia setup store: `export const useTagsVM = defineStore("tagsVM", () => { ... })`. `tags.ts` is the template.

A view-model may have parts, read as `useAppVM().form` or `useBranchesVM().picker`. A big part lives in its own file next to it (`branchPicker.ts`), a plain function the view-model calls once; it is not a store of its own.

A view-model may call `src/gateway/platform.ts` (file manager, URLs, pickers) besides its own gateway file. It reaches another group through that group's view-model (worktrees calls `useAppVM().openInIde`), or that group's store while it has none.

When a repository opens, `refresh({ saved: true })` shows what the last run of the app saw, at once. The backend asks git in the background and sends `state-changed` for each part; `savedCheck.ts` waits for those and reloads the parts that changed. Every other reload waits for the true answer.

A group asks for a reload by calling the view-model that owns it: a full reload is `useSyncVM().refresh()`, which asks each group for its part (`loadBranchInfo`, `loadGraphPage`, `loadStatus`, `loadOperationState`) and hands it back to it.
