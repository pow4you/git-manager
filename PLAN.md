# Git manager: plan

Status: approved 2026-12-08 (scope and stack as below). M1 and M2 implemented 2026-12-08, M3 to M5 on 2026-12-09. Auth decided: HTTPS through Git Credential Manager, tokens read with `git credential fill` (no keychain storage, no OAuth app).

## Problem

GitHub Desktop has the right feel (calm, few controls, plain-language actions) but no branch graph, no way to split or reshape commits, and it is tied to one GitHub account. Fork and GitKraken have the history tools but cost money and bury them in a busy UI; Gitnuro and Ungit look cluttered and still miss the operations. The goal is a small cross-platform app for branch and history work, with GitHub Desktop's simplicity, that hands diffs and conflicts to WebStorm.

## Must-haves for v1

Each item is tied to a situation that has already happened or happens routinely.

| Feature | Situation |
|---|---|
| Repo switcher (list of local repos, one click to switch) | Moving between card, prideflag, radial-menu, sliding-underline and others in `WebstormProjects` |
| Branch graph of local and remote branches | Seeing that the Card branch held three mixed commits and where they sat relative to `main` |
| Reshape a branch: reorder, squash, reword, drop, split a commit | Card: one commit used code that only arrived in the next; another bundled two unrelated changes |
| Resplit: move picked commits onto new branches cut from a base | Card: three mixed commits had to become three feature branches |
| Merge into a branch with a merge commit (`--no-ff`) | Card: each feature branch merged into `main` with a merge commit |
| Branch cleanup: list merged local branches and stale remote branches, delete selected in one go | Card: deleting merged branches locally; four stale `snyk-upgrade-*` branches on the remote |
| Changes view with hunk and line staging, syntax-highlighted unified hunks | Committing only part of a file; also reused as the "split commit" editor |
| Undo for every history-rewriting operation | Reshape and resplit rewrite refs; a mistake must cost one click, not a reflog search |
| Account profiles, assigned per repo (name, email, GitHub login, token) | Several GitHub accounts; commits and pushes must use the right one |
| PR and CI status per branch, "Create PR" | Kept from GitHub Desktop; knowing whether a branch is ready to merge |
| "Open in WebStorm" for files, diffs and conflicts | Diffs and conflict resolution stay in the IDE |

Plain-language labels throughout ("Update from main", "Merge into main", "Delete merged branches"), with the underlying git command shown on hover for transparency.

## Out of scope

- Side-by-side or word-level diffs, diff settings, blame. Use WebStorm.
- Merge-conflict editing. On conflict the app pauses the operation, lists conflicted files with "Open in WebStorm", and offers Continue / Abort.
- File history, stash management UI, submodules, LFS, worktrees, tags beyond display.
- Hosts other than GitHub. The git side works with any remote; only the PR/CI layer is GitHub-specific.

## Screens (rough wireframes)

Main window, the default view:

```
+----------------+-------------------------------------------+------------------------+
| [card       v] |  Graph                                    | Commit 3f2a1c          |
|----------------|  * o  main  Merge 'projects-search'       | "Add sliding underline"|
| Changes (3)    |  | o  Make the prideflag demo react...     | Lea, 2026-12-07        |
|----------------|  |/                                        |                        |
| LOCAL          |  o  Add a sliding underline...            | 4 files                |
|  main          |  | o  feature/x   (PR #12, CI ok)          |  src/a.vue  [WebStorm] |
|  feature/x  ^1 |  |/                                        |  src/b.ts   [WebStorm] |
| REMOTE origin  |  o  ...                                   |                        |
|  snyk-up.. (s) |                                           | [Cherry-pick to...]    |
|  snyk-up.. (s) |                                           | [Reshape from here]    |
|----------------|                                           |                        |
| [Clean up...]  |                                           |                        |
+----------------+-------------------------------------------+------------------------+
  (s) = stale / merged badge, ^1 = ahead count; account profile shown in the title bar
```

Changes (also the split-commit editor):

```
+--------------------------+-----------------------------------------------+
| [x] src/a.vue            | src/a.vue                        [WebStorm]   |
| [-] src/b.ts             | [x] @@ -10,6 +10,8 @@                         |
| [ ] README.md            |     [x] + const foo = ...                     |
|                          |     [ ] + console.log(foo)                    |
| Message: [............]  | [ ] @@ -40,3 +40,4 @@                         |
| [Commit to feature/x]    |     ...                                       |
+--------------------------+-----------------------------------------------+
  When splitting a commit: "Commit part 1 of N", repeated until nothing is left.
```

Reshape branch (visual interactive rebase):

```
Reshape feature/x onto main                         [Undo last] [Cancel] [Apply]
  ::  pick    a1b2  Add search box
  ::  split   c3d4  Search + unrelated footer fix   -> opens split editor
  ::  squash  e5f6  Fix typo in search
  ::  drop    0918  WIP
  (drag :: to reorder; action dropdown per row)
```

Resplit board:

```
Source: feature/mixed (base: main)                              [Create branches]
  Unassigned        | feature/search     | feature/footer    | feature/underline
  -----------       | --------------     | --------------    | -----------------
                    | a1b2 Add search    | c3d4b Footer fix  | 0918 Underline
                    | c3d4a Search part  |                   |
  Warnings: "c3d4a" touches lines first added in "a1b2"; keep them on the same branch or in this order.
```

Clean up dialog: two checklists (merged local branches; remote branches merged or older than N days), preselected, with a single "Delete selected" and a summary of the commands it will run.

## Stack

Recommendation: **Tauri 2 + Vue 3/TypeScript UI, Rust backend that calls the git CLI.**

- Tauri: small installers (around 10 MB against roughly 100 MB+ for Electron), low memory, one codebase for Windows, macOS and Linux. Vue matches the existing Nuxt/Vue work. Rust handles process management, parsing and graph layout.
- git CLI rather than libgit2: rebase, cherry-pick, merge and push behave exactly as in WebStorm and the terminal, including hooks, `.gitconfig`, Git Credential Manager (which already supports several GitHub accounts per host) and SSH config. libgit2 has no interactive rebase and weaker credential and hook support, so the hardest features would have to be reimplemented. Reads that turn out slow on large repos (graph, status) can later move to `gix` (gitoxide) without changing the UI.
- Syntax highlighting with Shiki in the UI. Tokens in the OS keychain (`keyring` crate). GitHub API via the REST endpoints with OAuth device-flow login per account profile.

Alternative: **Electron + Vue/TypeScript, Node backend with the git CLI** (via `simple-git` or plain `child_process`).

- For: TypeScript end to end, Chromium renders identically on all three platforms, larger ecosystem of examples.
- Against: much larger app and memory footprint; a second process model to secure.
- Tauri's main cost: it uses the system webview (WebView2, WebKit on macOS, WebKitGTK on Linux), so CSS and performance can differ per platform, and Linux WebKitGTK is the weakest of the three. For an app with simple UI this is acceptable; the graph view needs testing on Linux early.

## First milestone (M1): read-only graph plus branch cleanup

Small enough for a few sessions, and already replaces the `snyk-upgrade-*` cleanup done by hand.

1. Scaffold Tauri 2 + Vue 3 + TypeScript; build runs on Windows.
2. Repo list: add a folder, persist the list, switch between repos.
3. Branch sidebar: local and remote branches with ahead/behind counts and a "merged into main" badge.
4. Read-only graph: parse `git log --all --topo-order`, lay out lanes in Rust, render a virtualized list in the UI. Must stay smooth on card's full history.
5. Commit detail panel: message, author, file list, "Open in WebStorm".
6. Clean up dialog: delete selected merged local branches and remote branches (`git branch -d`, `git push origin --delete`), with a confirmation that lists the commands.

Later milestones, in order: M2 Changes view with hunk/line staging; M3 Reshape and split with undo; M4 Resplit board and merge with merge commit; M5 account profiles, PR and CI status.

## Open questions

- ~~HTTPS through Git Credential Manager, SSH with host aliases, or both for the several GitHub accounts?~~ HTTPS through GCM (2026-12-09).
- App name.
