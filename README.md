# Git Manager

A small desktop app for branch and history work, with diffs and conflicts handed to WebStorm. Scope, screens and milestones are in [PLAN.md](PLAN.md).

Stack: Tauri 2, Vue 3 + TypeScript, Rust backend that calls the git CLI.

## Status: M3

- Repo switcher (list stored in the app config dir, e.g. `%APPDATA%\dev.lea.gitmanager\repos.json`)
- Branch sidebar: local and remote branches, ahead/behind, merged and stale badges
- Read-only branch graph (lane layout in `src-tauri/src/graph.rs`, virtualized list in the UI)
- Commit detail with file list and "Open in WebStorm"
- Clean up dialog: delete merged local branches and merged or stale remote branches, with a preview of the commands and per-branch Restore
- Changes view: file list with staging checkboxes, syntax-highlighted hunks (Shiki), stage or unstage single lines by clicking or dragging over the gutter, hunk checkboxes, commit box with drafts kept per repo

- Reshape: reorder (drag or arrows), reword, squash into previous with a combined message, split, or drop the commits of the current branch, either since it left the default branch ("Reshape...") or from a chosen commit ("Reshape from here...")
- Split: the rebase stops at the commit, its changes come back as uncommitted changes, and the Changes view commits them in parts starting from the original message; then Continue
- Operation bar for a rebase, merge or cherry-pick in progress: conflicts go to WebStorm, then Continue or Abort
- Undo for reshapes: the branch tip before each finished operation is kept (also as a ref under `refs/git-manager/undo/`) and Undo puts the branch back with `git reset --keep`

Reshape runs `git rebase -i` with a todo written by the app (via `GIT_SEQUENCE_EDITOR`); messages are applied with `exec git commit --amend -F`, so git never opens an editor. State for in-progress operations and the undo log lives in `.git/git-manager/`.

Staging works on the real index, so it matches what WebStorm and `git status` show. Line staging builds a patch from the displayed diff and applies it with `git apply --cached`; a selection made on an outdated diff is refused.

## Requirements

- git on PATH
- Rust (stable, via rustup) and, on Windows, the MSVC build tools and WebView2
- Node 20+ and pnpm 8

On this machine Node comes from WebStorm and pnpm through npx:

```powershell
$env:Path = "$env:APPDATA\JetBrains\WebStorm2026.2\node\versions\24.22.1;$env:USERPROFILE\.cargo\bin;$env:Path"
npx -y pnpm@8.15.9 install
npx -y pnpm@8.15.9 tauri dev
```

## Tests

```powershell
cd src-tauri; cargo test
```

The fixture tests create throwaway repositories in the temp dir with a local bare repository as the remote, so nothing is pushed anywhere.

## UI without Tauri

`npx -y pnpm@8.15.9 dev` alone serves the UI at http://localhost:1420. Outside Tauri it uses `src/dev/mock-ipc.ts`, which replays backend output recorded in `src/dev/fixture.json` (regenerate with the ignored `dump_ui_fixture` test). Staging and deleting only pretend to succeed there.

## Open in WebStorm

The launcher is looked up in this order: `WEBSTORM_PATH`, `webstorm64.exe`/`webstorm` on PATH, the default JetBrains install folder (Windows) or `/Applications/WebStorm.app` (macOS).
