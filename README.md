# Git Manager

A small desktop app for branch and history work, with diffs and conflicts handed to WebStorm. Scope, screens and milestones are in [PLAN.md](PLAN.md).

Stack: Tauri 2, Vue 3 + TypeScript, Rust backend that calls the git CLI.

## Status: M5 done (roadmap from M6 on in PLAN.md)

- Repo switcher (list stored in the app config dir, e.g. `%APPDATA%\dev.lea.gitmanager\repos.json`)
- Branch sidebar: local and remote branches, ahead/behind, merged and stale badges
- Read-only branch graph (lane layout in `src-tauri/src/graph.rs`, virtualized list in the UI)
- Commit detail with file list and "Open in WebStorm"
- Clean up dialog: delete merged local branches and merged or stale remote branches, with a preview of the commands and per-branch Restore
- Changes view: file list with staging checkboxes, syntax-highlighted hunks (Shiki), stage or unstage single lines by clicking or dragging over the gutter, hunk checkboxes, commit box with drafts kept per repo
- Reshape: reorder (drag or arrows), reword, squash into previous with a combined message, split, or drop the commits of the current branch, either since it left the default branch ("Reshape...") or from a chosen commit ("Reshape from here...")
- Split: the rebase stops at the commit, its changes come back as uncommitted changes, and the Changes view commits them in parts starting from the original message; then Continue
- Operation bar for a rebase, merge or cherry-pick in progress: conflicts go to WebStorm, then Continue or Abort
- Branch menu (right-click or "..." on a branch): Switch to, Check out as local branch, Merge into main or the current branch, Resplit
- Resplit board: the commits of a branch since it left the base become cards in columns, one column per new branch (one per commit to start); drag cards or use "Move to"; every change is checked and a commit that does not apply without an earlier one is flagged with its files; optionally delete the source branch afterwards
- Merge with a merge commit (`--no-ff`): shows how many commits come in and which files would conflict; editable message
- Account profiles (label, commit name and email, GitHub login), stored in the app config dir (`profiles.json`); "Use for this repo" writes `user.name`, `user.email` and `credential.https://github.com.username` to the repo's own config, so Git Credential Manager picks that GitHub account for pushes
- Pull requests and CI per branch: open PRs (`#12`, click to open) and a check dot (green passed, amber running, red failed; click opens the run) for the default branch, PR branches and every local branch on the GitHub remote
- Push a branch (`git push --set-upstream`, never forced) and "Create pull request..." with title and description from the commits; unpushed commits are pushed first
- Undo for reshape, resplit and merge: every ref the operation changed goes back, as long as nothing was committed on top since

Resplit never touches the work tree: each commit is cherry-picked in memory with `git merge-tree --write-tree` and `git commit-tree` (original author, date and message), a commit already sitting on the new tip is reused, and the branches are created in one `git update-ref --stdin` transaction. Merging into a branch that is not checked out works the same way; on conflicts it asks to switch to that branch, where `git merge --no-ff` stops for WebStorm and the operation bar. This needs git 2.40 or newer.

GitHub access reuses Git Credential Manager: the app asks for the pinned account's token with `git credential fill` (GCM shows its sign-in window the first time) and keeps it in memory only. "Sign in again" in Accounts runs `git credential reject` and signs in anew. PRs and checks are loaded on repo switch, Fetch, Refresh, and on window focus at most every two minutes. `GIT_MANAGER_GITHUB_API` points the app at another API base (used by the tests).

Reshape runs `git rebase -i` with a todo written by the app (via `GIT_SEQUENCE_EDITOR`); messages are applied with `exec git commit --amend -F`, so git never opens an editor. State for in-progress operations and the undo log lives in `.git/git-manager/`.

Staging works on the real index, so it matches what WebStorm and `git status` show. Line staging builds a patch from the displayed diff and applies it with `git apply --cached`; a selection made on an outdated diff is refused.

## Requirements

- git 2.40+ on PATH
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
