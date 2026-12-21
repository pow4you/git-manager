# Stores

The frontend's own model: a cache and a shortcut, so the backend doesn't need to know everything.

They keep:
- backend data the UI already has (branches, graph rows, forge status);
- state the backend never needs (selection, folds, drafts, open dialogs, layout).

Plain state and getters. No `api`, no Tauri, no fetching. A view-model fills them (see `src/viewmodels/README.md` for which one writes which). The UI can search and filter what's here without asking the backend.

Since the MVVM rework (2026-12-20) no store calls the backend; `src/layerRules.test.ts` keeps it that way.
