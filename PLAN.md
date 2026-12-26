# Git manager: plan

Status (2026-12-26): 1.0.0 is out since 2026-12-25, with M52, M56 and M57, built by the release workflow for Windows, macOS and Linux. Next are M53 to M55 and M58; what the entry below lists as open for a screen reader, stacks and GitLab still is.

Status (2026-12-25): 1.0.0, the Christmas release, is ready on `feat/visual-fixes` and not merged or published yet. M52, M56 and M57 are built and in it, with the search field in the toolbar, the new logo, text that no longer runs out of its box in small windows or with large text, and previews and diffs for pictures, sounds, videos, PDFs and documents (all drawn by packages: pixelmatch, wavesurfer.js, pdf.js, docx-preview, read-excel-file, markdown-it; PowerPoint is left out, there is no maintained package). Tried in the desktop app on macOS, on a throwaway repository: stack checks, syncing a stack, bisect and undo (M51). Still open: a trial run of the release workflow, a check with a screen reader (M52), and stacks and a signed-in GitLab account on the real services. The release notes are in `docs/releases/1.0.0.md`. M53 to M55 come after it.

Status (2026-12-23): M39 to M50 are done and merged into main; M51 (stacks) is done and merged too (version 0.0.51). M39's testing sheet has been gone through. M52 is next. **1.0.0 is the Christmas release, planned for 2026-12-25**: M52, the push and pull part of M56, trying the features listed here, a trial run of the release workflow, and the README. M53 to M55 come after it. Newer than that sheet, and not noted as tried in the desktop app: hiding branches and Only this branch (M43), large diffs (M44), files dropped on the release dialogs and a signed-in GitLab account (M45), Commit later with the system's scheduler (M46), "Run a command here" (M47), and stacks, stack checks and bisect (M51), which have not been on a real GitHub or GitLab either. The release workflow (M45) has not run yet; it starts with the next version tag.

Status (2026-12-19): everything up to M38 is merged into main: M22 to M27, M35, M36 (frontend rework), M37 (feedback and crash reports) and M38 (setup checks and clone fixes). Every feature still open in those milestones, and every Phase 8 proposal, is cancelled where it stands and moved, re-sorted and fleshed out, into Phase 9 near the end of this file (M39 to M53), together with the strongest ideas from the market analysis "State of the art in Git clients" (2026-12-15). Models wait: first the commit engine's static and dynamic analysis gets better in measured cycles (M47), then models come smallest first: classifiers, fast "system one" models, code completion models, and a full LLM last (M53). The status lines below are history.

Status (2026-12-15): M35 (release files) is approved and comes next, ahead of Phase 8: a release's files, attaching built files from disk, and the build run behind a tag. It is the immediate work; nothing else is started before it.

Status (2026-12-15, later): M35 is built on the branch `M35`, not merged into main yet: files on release rows, GitHub uploads, the Attach files dialog, Files in New release, GitLab uploads through the package registry, the runs behind a tag, the draft-then-tag order, the publish question, `?release-files` mock data, screenshots and the how-to. Uploads were tried on real GitHub; GitLab uploads and the draft-then-tag order only against the stub and the browser build.

Status (2026-12-14, later): M24 (speed on big repositories) is built on a branch with a pull request, not merged: measurements, paged graph, commit-graph upkeep and safe reads in partial clones; see M24 for the numbers.

Status (2026-12-14, M25): M25 (forge layer) is built on the branch `claude/project-thread-nhn36z`, not merged yet. `src-tauri/src/forge/` replaces `github.rs`: one module of plain functions per provider (`github.rs`, `gitlab.rs`) picked by a `match` on the host's kind; auth through GCM per host (`auth.rs`); one HTTP client per account with ETags and a pause while rate-limited (`http.rs`); the last good state per repo on disk (`cache.rs`), shown when a repo opens and, with its age, when the forge cannot be reached. GitLab: merge requests, pipeline jobs as checks, Create merge request (draft as `Draft:`), accounts with their private commit address, projects in the Clone list, profile pictures; subgroups work. Hosts other than github.com and gitlab.com are named in Settings, General, Hosts. Profiles have a host. Labels follow the host ("Open merge request !12"). While a shown check runs, the app asks again every 20 s, backing off to 2 minutes. Left for later: the GraphQL query for open PRs with `statusCheckRollup` (ETags already make repeat calls free), releases (with their UI in M26), publishing to GitLab, and GitLab authors' pictures in the graph. The frontend still says `github` in store and command names, to stay clear of the M22 to M24 branches; renaming is M28 tidy-up. Checked with unit and fixture tests (a stub GitLab server) and in the browser build with mock data (`?gitlab`); not yet against a real GitLab.

Status (2026-12-14): M19, M20 and M21 are merged into main (`42e51f8`); the M6 shakedown is still pending. Ideas from a brainstorm on 2026-12-13/14 (a survey of other git tools and a list of history-rewriting features) are sorted into Phase 8 below as proposals, M28 to M34, plus a list of later ideas and the questions they raise. Nothing in Phase 8 is approved, and where it goes in the order is open. Rotating log files for the Rust backend are being added on a separate branch; M23's git log builds on them.

Status (2026-12-11, later): Phase 7 (M20 to M27) approved: execution compared with Git Revenge, GitVolt, Fork and GitKraken, plus forge sections, worktrees, tags, clone options, and keyboard and search. The graph look follows Fork. Approved 2026-12-11. On 2026-12-12 M20 (find anything: branch picker, search, favourites) was put first and the rest moved up one; it can start now that M19 is done.

Status (2026-12-12, night): M21 is done on the branch `M21` (which has M20), not merged yet. Built: metro colours, square bends, Fork dots and rings, the default branch held in column 0, branch bubbles with host marks and hover highlight, message after each row's own lanes with ↩ for a body, columns (author picture, SHA, local date) with dragged widths, folded merges (Rust layout without the hidden commits; a stash whose base is folded sits above the merge), stash rows with dotted lines and their own detail, and one context menu with icons, variant chips, submenus and keys, whose variants also show in search everything. Reset gained Soft and Hard in the backend (Hard refuses with uncommitted changes; Undo restores). Left out as the spec says, because the app does not offer them yet: Create tag, cherry-pick and revert without commit, worktrees, compare a stash with the uncommitted changes; GitLab pictures wait for M25. Pictures use the login from noreply addresses (`avatars.githubusercontent.com/<login>`, the M11 cache) rather than `u/<id>`. Not done yet: the side-by-side check against Fork on this repository, and any run in the desktop app; checked in the browser build with mock data, whose layout is a TypeScript copy of the Rust one (`src/dev/mockLayout.ts`).

Status (2026-12-12, evening): M20 is done on the branch `M20`, not merged into main yet: recent checkouts, tags, commit search, graph search and the file list from Rust; fuzzysort matching; favourites and one sort order for sidebar and picker; the branch picker (Ctrl+B), search everything (Ctrl+P) and graph search (Ctrl+F); README, HOW-TO-USE and screenshots (`branch-picker`, `search`, `graph-search`, the others retaken). Checked in the browser build with mock data; not yet in the desktop app. M21 is next.

Status (2026-12-12, later): M19 is merged into main. M20 started on the branch `M20`.

Status (2026-12-12): M19 (UI overhaul) is done on the branch `M19`, not merged yet. The UI before it is kept on `legacy/ui-v1` (at `3524079`). M18 is merged into main.

Status (2026-12-10): M18 is built on the branch `M18` (not merged). One engine (`src-tauri/src/commit_plan/`) behind the Commit and Suggest split buttons replaces the M15 splitter and the M16 auto brancher; the old code is kept on `legacy/splitter-v1` (at `b5848d5`).

Status (2026-12-09): M1 to M5 are done. The roadmap M6 to M15 below was approved on 2026-12-09, after being regrouped into three phases with Settings and the IDE choice added as M6. M6 is built except the shakedown on real repositories (step 3), which needs the real app on this machine. M7 is built: the Slate direction was chosen from three mockups (Slate, Ink, Sand), and the name stays "Git Manager".

## Problem

GitHub Desktop has the right feel (calm, few controls, plain-language actions) but no branch graph, no way to split or reshape commits, and it is tied to one GitHub account. Fork and GitKraken have the history tools but cost money and bury them in a busy UI; Gitnuro and Ungit look cluttered and still miss the operations. The goal is a small cross-platform app for branch and history work, with GitHub Desktop's simplicity, that hands diffs and conflicts to WebStorm.

## Decisions

- Stack: Tauri 2 with a Vue 3 + TypeScript UI, and a Rust backend that calls the git CLI (details under "Stack" in the appendix).
- GitHub auth (GitLab the same way from M25): HTTPS through Git Credential Manager. Each repo is pinned to an account with `credential.https://github.com.username`; the API token is read with `git credential fill` and kept in memory only. No keychain storage, no OAuth app (decided 2026-12-09). Changed 2026-12-24: the app signs in in the browser as an OAuth app of its own (GitHub, GitLab, Codeberg, Gitea) and hands the token to git's credential helper; Git Credential Manager is optional. See `docs/browser-login.md`.
- Diffs are shown read-only in the app; editing and conflict resolution happen in your IDE (WebStorm by default, selectable globally and per repo from M6).
- Every operation that moves or deletes refs goes through the undo log (one click back, as long as nothing was committed on top since).
- Undo is local only (decided 2026-12-13): it puts back the local refs the last operation changed and never touches the remote. A queued push can be cancelled before it runs; once a push has gone out, undoing locally leaves the branch diverged from its upstream, and the next push is refused rather than forced. The fix for something already pushed is a new commit or a revert.
- Plain-language labels ("Update from main", "Merge into main", "Delete merged branches"), with the git command shown on hover.
- Sizes follow the golden ratio (decided 2026-12-14): 13 px base, type in steps of √φ, Fibonacci spacing, rows 27 px, controls 34, toolbar 44 (≈ 13·φ^2.5), and panes sidebar : detail : graph = 1 : φ : φ³, the sidebar at least 233 px. The tokens are at the top of `src/style.css`; the design is in a Claude design canvas.

## Roadmap

| # | Milestone | Status | Needs |
|---|---|---|---|
| M1 | Read-only graph, branch cleanup | done `aed84ec` | |
| M2 | Changes view with hunk and line staging | done `2cae49d` | |
| M3 | Reshape and split, with undo | done `5b117fa` | |
| M4 | Resplit board, merge with merge commit | done `bccc646` | |
| M5 | Account profiles, PR and CI status, push, create PR | done `7a7dd65` | |
| **Phase 1: daily driver** | | | |
| M6 | Settings, IDE choice, shakedown | built; shakedown moved to M39 | |
| M7 | Look and feel, logo | built | M6 |
| M8 | File trees with line counts, commit preview | built | M7 |
| M9 | Acting from the graph and the sidebar | built | M8 |
| M10 | Syncing and stash | built | M9 |
| **Phase 2: GitHub and repositories** | | | |
| M11 | GitHub accounts, new, clone and publish repositories | built | M10 |
| **Phase 3: speed and automation** | | | |
| M12 | Shortcuts: drag and drop, resplit then merge | built | M9 |
| M13 | Commit message and split helpers (rule-based) | built | M8 |
| M14 | Timed and staggered commits and pushes | built | M10 |
| M15 | Splitter rework: symbol blocks, line view, evidence-based groups | built | M13 |
| M16 | Branching rework: default branch, naming, layouts, auto brancher | built | M15 |
| M17 | Local model for commit messages | cancelled, moved to M53 | M18 |
| **Phase 5: one commit button** | | | |
| M18 | Commit splits and branches in one step | merged; rest moved to M46 | M16 |
| **Phase 6: UI overhaul** | | | |
| M19 | Components, Pinia stores, strings in i18n | merged | M18 |
| **Phase 7: execution** | | | |
| M20 | Find anything: branch picker, search, favourites | merged | M19 |
| M21 | Graph and menus: Fork-style rows, square bends, stash rows, context menus | merged | M19 |
| M22 | Sidebar sections, worktrees, tags | merged; rest moved to M43 | M19 |
| M23 | Shortcuts, git log, conflict check | merged; undo gap moved to M41 | M19 |
| M24 | Speed on big repositories | merged; rest moved to M44 | M19 |
| M25 | Forge layer: GitHub and GitLab | merged; rest moved to M40, M45 | M19 |
| M26 | Pull and merge requests, pipelines, releases | merged; rest moved to M45 | M22, M25 |
| M27 | Clone dialog with big-repository options | merged; real-repo check moved to M39 | M24, M25 |
| **Release files (approved 2026-12-15)** | | | |
| M35 | Release files: show, attach from disk, the build behind a tag | merged; rest moved to M45 | M26 |
| **Frontend rework v4 (started 2026-12-16)** | | | |
| M36 | Foundation: Tailwind on the tokens, Reka under dialogs and selects, palettes | merged; rest moved to M39 | M35 |
| M37 | Feedback, bug and crash reports | merged | M36 |
| M38 | Setup checks, git outside PATH, clone fixes | merged | M37 |
| **Phase 8: trust, then deeper history work (proposed 2026-12-14, cancelled 2026-12-19)** | | | |
| M28 | Tidy-up: shared mechanics, same components | cancelled, moved to M40 | M21 |
| M29 | Sizing on the golden ratio | done in M36 | M28 |
| M30 | Absorb fixes into earlier commits, patch diffs after rewrites | cancelled, moved to M42, M49 | M18 |
| M31 | Recovery timeline: snapshots of uncommitted work, operation log, lost commits | cancelled, moved to M48 | M21 |
| M32 | Change IDs that survive rewrites, with a history per change | cancelled, moved to M50 | M31 |
| M33 | Regroup commits with a model, with proof that nothing changed | cancelled, moved to M53 | M17, M18 |
| M34 | Stack sync and stack checks | cancelled, moved to M51 | M22, M24, M26 |
| **Phase 9: the open work, re-sorted (2026-12-19)** | | | |
| M39 | Shakedown and loose checks | done | |
| M40 | Tidy-up | done | |
| M41 | Undo that cannot miss: write-ahead undo, Redo, detached HEAD, archive | done | M40 |
| M42 | Previews before risky actions: rebase, push and commit receipts | done | M41 |
| M43 | Graph and sidebar leftovers, focus graph | done | |
| M44 | Big repositories and big diffs | done | |
| M45 | Forge and release leftovers | done | |
| M46 | Commit engine leftovers | done | M40 |
| M47 | The analysis cycle: static and dynamic | done | M46 |
| M48 | Recovery timeline | done | M41 |
| M49 | History surgery: absorb, recorded resolutions | done | M47 |
| M50 | Change IDs | done | M48 |
| M51 | Stacks: sync, checks, bisect | done | M42, M47 |
| M52 | Accessibility | built, screen reader check open | |
| M53 | Models, smallest first | proposed | M47 |
| M54 | Pipeline builder (nodes) | proposed | M45, M47 |
| M55 | The missing browser logins | planned, after 1.0.0 | |
| M56 | Progress you can trust | done | |
| M57 | One short menu per thing, toolbar menus, pull before switching | done | |
| M58 | Support switch and sharing | the switches are built on `feat/support-line`; sharing is planned | |

Why this order:
- Phase 1 makes the app usable every day without WebStorm's git window: seeing changes in full, acting on commits, staying in sync. Phase 2 adds what you need once per repository. Phase 3 speeds up work the app can already do.
- Settings and the IDE choice come first (M6): "Open in WebStorm" is on every file list, and the shakedown that checks it should check the version that lets you pick the IDE. The Settings view is also where theme and other options from later milestones go.
- Styling comes right after (M7) because every later milestone adds screens. Done early, it is done once, and new screens are built in the final look; the Settings view is the only screen restyled after the fact.
- Drag and drop (M12) waits until the operations it triggers exist (move and copy commits arrive in M9).
- The local model (M17) builds on the rule-based messages, which M15 reworks; it waits until those settle.
- M15 and M16 came out of the review of M13 (2026-12-09): the split groups and messages were not good enough, the dialog had no line view, and "Suggest branches" was too hard to find.

## Done

- **M1:** repo switcher; branch sidebar with ahead/behind and merged/stale badges; branch graph with lanes laid out in Rust and a virtualized list; commit detail; Clean up dialog that deletes merged and stale branches locally and on the remote, with per-branch Restore.
- **M2:** Changes view on the real index: staging checkboxes, Shiki-highlighted hunks, staging single lines by click or drag, commit box with drafts per repo.
- **M3:** Reshape (reorder, reword, squash, split, drop) through `git rebase -i` with an app-written todo; split commits are redone in parts in Changes; operation bar with Continue and Abort; Undo.
- **M4:** resplit board (in-memory cherry-picks onto new branches, conflicts flagged per commit); merge with `--no-ff`, in memory when the target is not checked out; branch menu; undo across several refs.
- **M5:** account profiles per repo; PR numbers and CI dots per branch; push with upstream; Create pull request with title and description from the commits.

## Phase 1: daily driver

### M6: settings, IDE choice, shakedown

1. Settings, opened from a gear button at the right end of the toolbar and shown in place of the main panes. The button toggles it; Escape or a click anywhere outside closes it, and unsaved edits block closing until saved or discarded. Sections:
   - General: stale-branch age for Clean up (moved out of the dialog), what window focus refreshes.
   - IDE: global default and the current repo's override (see 2).
   - Accounts: the profiles from the Accounts dialog, which then opens this section.
   - About: version, git version, where settings and the undo log are stored.

   Settings live in `settings.json` in the app config dir; per-repo values are keyed by repo path. Later milestones add their options here (theme in M7, the queue in M14, the model in M15).
2. Choose the IDE, as a global default plus "Use default / <IDE>" per repo:
   - Detected automatically: JetBrains IDEs (WebStorm, IntelliJ IDEA, PyCharm, RustRover, PhpStorm, GoLand, CLion, Rider) from Program Files, JetBrains Toolbox and PATH, plus VS Code, Cursor, Zed and Sublime Text. Each shows the version and path found.
   - "Custom command" with `{repo}`, `{file}` and `{line}` placeholders, for anything else.
   - Each IDE has a known way to open the repo, a file, and a file at a line (JetBrains `--line N <file>`, VS Code `-g <file>:<line>`). The diff views open a file at the clicked line.
   - Every "Open in WebStorm" button becomes "Open in <chosen IDE>", including conflicted files in the operation bar.
   - A "Test" button opens the current repo in the chosen IDE and shows the error if it fails.
3. Shakedown on real repositories: run the app on card and the other repos in `WebstormProjects` and fix what breaks or feels clumsy. Confirm in particular: opening files in the IDE, the GCM sign-in and PR/CI loading, and graph speed on card's full history.

   Testing sheet (added 2026-12-14), answered in one line such as `1✓ 2✓ 3✓ 4✓ 5✗ 6: slow scroll`:
   1. card, full history: the graph loads and scrolls without feeling sluggish.
   2. Another repo in `WebstormProjects`: opens and switches cleanly, the graph looks right.
   3. Open in IDE: a file opens in the chosen IDE at the clicked line.
   4. The Git Credential Manager sign-in works in the real app.
   5. Pull requests and CI status load.
   6. Anything that broke, lagged or felt awkward.

   The brainstorm's view was that features have run ahead of this check; see the ordering question under Open questions. The backend log files (2026-12-14) should make failures found here easier to report.

Cancelled 2026-12-19: the shakedown moved to M39.

### M7: look and feel, logo

1. Styling pass, away from uniform white: tinted sidebar and toolbar, one accent color, clearer selection and hover states, a lane palette that reads well in light and dark mode. Two or three directions shown as mockups first; the chosen one is applied. Also add responsive, snappy animations.
2. Theme setting (light, dark, follow the system) in Settings.
3. An own app icon replacing Tauri's default: SVG source in the repo, all sizes generated with `tauri icon`.

### M8: file trees with line counts, commit preview

1. One file tree component for every file list: Changes, commit detail, and the split editor. Folders collapse and expand (state kept per view and repo). Each file shows its status letter and `+added -deleted` lines; each folder shows the sum of its files. Single-child folders are joined (`src/components/`), as in WebStorm. Binary files show "binary" instead of counts.
2. In Changes, folder checkboxes stage or unstage everything below them (tri-state, like the file checkboxes now).
3. Line counts from git: `git diff --numstat -z` against the first parent for commits; staged plus unstaged numstat for the work tree; untracked files count as all added (capped like the diff view).
4. Commit preview: clicking a file in a commit's tree splits the middle area into the graph on top and a read-only diff below, with a draggable divider (size remembered). It reuses the Changes diff view: Shiki highlighting, hunks, line numbers. Up and Down move between files in the tree, Esc closes the preview. "Open in WebStorm" stays on every file. Merge commits are shown against their first parent, labelled as such.

```
+--------+---------------------------+-----------------+
| LOCAL  | Graph                     | Commit 3f2a1c   |
|  main  |  * o main  Merge ...      | "Add underline" |
|  feat  |  | o feat  Add search     |                 |
|        |  |/                      | v src/  +12 -3  |
|        |===========================|   a.vue +10 -1  |
|        | src/a.vue  +10 -1  [WS] x |   b.ts   +2 -2  |
|        | M -10,6 +10,8 M         | README  binary  |
|        | + const foo = ...         |                 |
+--------+---------------------------+-----------------+
```

### M9: acting from the graph and the sidebar

1. Uncommitted changes as the top row of the graph when the work tree is dirty: a hollow node on HEAD's lane labelled "Uncommitted changes (3 files, +40 -12)". Selecting it shows the work-tree file tree and diff preview like a commit, with a button to open Changes. During a rebase or merge, the row shows that state instead.
2. Right-click menu on a commit row (each item shows its git command on hover; history-rewriting items go through the undo log):
   - Create branch here...
   - Move to branch...: copy the commit onto another branch (in-memory cherry-pick, as in resplit) and remove it from the current one (rebase drop), as one undoable operation. Only offered for commits on the current branch that are not yet on the default branch.
   - Copy to branch...: the same without removing it (cherry-pick).
   - Reshape from here..., plus shortcuts that open the reshape dialog with the action preset: Reword..., Squash into previous, Drop.
   - Revert...: a new commit that undoes it (`git revert`; conflicts go to the operation bar).
   - Reset current branch to here...: the commits after it go back to uncommitted changes (`git reset --mixed`), with Undo. A harder reset is left out on purpose.
   - Check out this commit (detached HEAD), with a warning.
   - Copy hash, Copy message, Open on GitHub.
   - Right-clicking a branch label on a row opens the same branch menu as the sidebar.
3. New branch from the sidebar: a "+" next to the Local heading and "New branch from here..." in the branch menu. The dialog has a name field (checked live with `git check-ref-format`, existing names flagged), a start point (current branch, any branch, or the commit when opened from the graph), and "Switch to it" (on by default; uncommitted changes come along, as with `git switch -c`).
4. Rename and delete in the branch menu. Delete warns when the branch is not merged and can be undone.

### M10: syncing and stash

1. Pull for the current branch: fetch, then fast-forward. If the branches have diverged, choose "Merge" or "Rebase onto upstream"; conflicts go to the operation bar; undoable.
2. "Update from main" for a feature branch: merge main into it with a merge commit, or rebase it onto main (reusing the reshape machinery). Expected conflicts are shown first, from `git merge-tree`.
3. Stash: "Stash changes" (optionally with untracked files) with a message; a Stashes section in the sidebar with Apply, Pop and Drop. When switching branches, reshaping or merging is blocked by uncommitted changes, offer "Stash and continue", and restore the stash afterwards on request.
4. A Push button in the toolbar for the current branch, showing how many commits are unpushed. It becomes "Publish" for repos without a GitHub remote once M11 adds publishing.

## Phase 2: GitHub and repositories

### M11: GitHub accounts, new, clone and publish repositories

1. Sign in with GitHub from the app: "Add GitHub account" asks Git Credential Manager for a new account (GCM shows its browser sign-in), then reads `GET /user` and `GET /user/emails` to create the profile: name, login, and the account's `noreply` email as the suggested commit email. Still no token stored by the app.
2. Profile pictures: `avatar_url` cached on disk per login and shown on the toolbar account button, in Accounts, and next to PR authors.
3. New repository: pick a folder and name; `git init -b main`, an optional `.gitignore` from GitHub's templates (`GET /gitignore/templates`), an optional README, and a first commit. It is added to the repo list.
4. Clone from GitHub: a searchable list of the signed-in accounts' repositories and their organizations' (`GET /user/repos`), or a pasted URL. The target folder defaults to the parent of the current repo (e.g. `WebstormProjects`). `git clone --progress` with a progress bar; the profile for the account used is applied to the clone.
5. Publish to GitHub: create the repository (`POST /user/repos` or `/orgs/{org}/repos`; name, description, private by default, visibility confirmed before creating), add it as `origin`, and push the current branch with upstream.

## Phase 3: speed and automation

### M12: shortcuts: drag and drop, resplit then merge

1. Drag and drop:
   - Drag a branch onto another branch (sidebar or graph label) to open the merge dialog.
   - Drag a commit onto a branch: "Move here" or "Copy here" (the M9 operations).
   - Drag commits of the current branch up or down in the graph to open Reshape with that order preset.
   - Drag files between "Not staged" and "Staged" in Changes. (Dropped: since M8 the Changes view is one tree with a checkbox per file and folder, so there are no two lists to drag between.)
   - Drop a folder from Explorer or Finder onto the window to add it as a repository.
2. Resplit then merge: an option on the resplit board, "Merge each new branch into main with a merge commit". The merges run in board order, in memory when main is not checked out; they stop at the first conflict, and everything up to that point is one undoable operation. This covers the full Card case in one step.

### M13: commit message and split helpers (rule-based)

1. Prewritten commit messages: the staged diff is mapped to the symbols it touches, down to function level (functions, methods, classes, Vue components, exported constants, CSS selectors). This uses tree-sitter grammars (TypeScript, JavaScript, Vue script blocks, Rust, Python, CSS, JSON) and finds the enclosing node of each changed line range. The summary line comes from templates ("Add highlightMatch to search.ts", "Update search and footer (3 files)"). The description lists per file what was added, changed or removed. Offered with a "Suggest" button; never overwrites text you typed.
2. Automatic commit splitting: proposes how to split the uncommitted changes (or a commit being split) into several commits. Hunks that use a symbol added elsewhere stay with or after it, tests stay with the code they test, and unrelated folders separate. Each group gets a prewritten message. You review, move hunks between groups, rename, then "Commit all" stages and commits group by group, as one undoable operation.
3. Auto brancher: "Suggest branches" on the resplit board groups commits into branches. A commit that touches lines added by another goes on the same branch, after it; commits with disjoint files and symbols go to separate branches; names come from the messages. It only fills the board; nothing is created until you confirm.

### M14: timed and staggered commits and pushes

1. Scheduled push or commit: queue "push branch X" or "commit what is staged" for a set time. Runs while the app is open; when it is closed, a scheduled task (Windows Task Scheduler first) starts the app in a headless queue mode (`git-manager --run-queue`). Before running, it checks that the branch is unchanged since scheduling and never forces; anything rejected stays in the queue with the reason and a notification.
2. Drip-feed pushes: push the local commits of a branch one at a time (`git push <remote> <commit>:refs/heads/<branch>`), at an interval or once per day, through the same queue. Commits keep their real dates.
3. Spread commit dates: rewrite the author and commit dates of a range of unpushed commits so they spread across a chosen window (date range, weekdays, hours), keeping their order. Done in memory like resplit, previewed as a table of old and new dates, and undoable. Refused for commits that are already pushed.
4. A Queue view listing scheduled and pending items, with Cancel and Run now.

## Phase 4: rework after the M13 review (proposed 2026-12-09)

### M15: splitter rework

The goal: uncommitted changes become one or several commits, and changes only go together when there is evidence that they belong together. Anything without evidence stays uncommitted until you place it.

1. Blocks per symbol. Changes are cut at symbol boundaries (function, method, class, Vue block, CSS rule, JSON key), not at git's hunks: a hunk that spans two functions becomes two blocks, two hunks in one function become one block. Import lines form one block per set of blocks they serve; other lines outside any symbol form one block per file. Blank and comment lines go with their neighbour. Cutting uses the line-level patches the Changes view already builds for line staging.
2. Line view. Each block is shown as its diff lines with line numbers, under a header with the symbol and file ("highlightMatch, src/search.ts"). Single lines or line ranges can be selected and dragged to another group, which splits the block.
3. Evidence between blocks. Every link has a kind and a strength:
   - Strong: a block uses a name that another block adds or renames; the same rename (old name to new name) appears in several blocks; an added import is for a name used in another block; a test block calls the symbol another block changes; lines removed in one block reappear in another (a move); a manifest and its lockfile (package.json and pnpm-lock.yaml, Cargo.toml and Cargo.lock).
   - Weak: same file, same folder, a test file named after a code file. Shown as hints on unsure blocks. Co-change history is not used yet (open question below).
   Groups are the connected parts over strong links. Weak links only break ties and order groups; they never pull a block into a group on their own.
4. Unsure goes to Uncommitted. A block with no strong link to anything, or links into two different groups, starts in the Uncommitted column with the reason ("no link found", "used by both group 1 and group 3"). Exception: a file whose blocks have no links at all and is the only change in its folder may form its own group.
5. Kinds of change. Before grouping, each block is classified: whitespace or formatting only, comment only, rename, move, dependency, test, docs, code. Formatting-only and comment-only blocks gather in their own groups ("Format files", "Update comments"); a rename across files is one group ("Rename X to Y").
6. Messages follow the kind and the evidence: "Rename fetchRepo to loadRepo (5 files)", "Add highlightMatch and use it in search and results", "Update vue to 3.5.13", "Test highlightMatch". The description lists each block with what happened to it. Still rule-based; M17 can rewrite them.
7. Reasons shown. Each block shows why it is where it is (a short line such as "uses highlightMatch from group 1"), so a wrong group can be fixed by seeing the wrong link.

### M16: branching rework

1. Default branch detection, in this order: a per-repository override in Settings, then `origin/HEAD`, then the default branch GitHub reports for the repository, then `init.defaultBranch`, then `main`, `master`, `trunk`, `develop` among the local branches. Settings shows which rule decided it.
2. One naming rule for new branches, used by every dialog (resplit, auto brancher, new branch, split): a pattern per repository, default `{type}/{name}`, where `{type}` comes from the commit message (feat, fix, docs, test, refactor, chore) and `{name}` is the verb-stripped name from M13. Options: prefix (such as your initials), word limit, `{type}` off. The resplit board's own slug function goes away.
3. Branch layouts: presets for the long-lived branches of a repository, chosen in Settings per repository:
   - Simple: main plus feature branches.
   - Environments: feature branches merge into `main`; promotion chain `main` to `testing` to `deploy/prod`, each step a merge commit through "Promote to testing" and "Promote to prod".
   - Time-boxed: work branches `day/2026-12-09`, `week/2026-W50`, `sprint/<n>` cut from the integration branch, merged back when the period ends; "Start today's branch" creates the current one.
   - Custom: the same fields edited by hand.
   A layout gives the sidebar sections per role (production, testing, integration, work), marks branches that must not get direct commits, and decides where new branches start and merge.
4. Auto brancher (new): work does not land on a protected branch by accident.
   - Committing on a protected branch: the commit button becomes "Commit to new branch <name>" with the name from the message; "Commit here anyway" stays one click away.
   - After "Commit all" in the splitter: the new commits are grouped with the branch suggestions below and you can put each group on its own branch from the integration branch, leaving the current branch where it was.
   - Local commits on a protected branch that the remote does not have: a banner offers "Move to branches", which opens the resplit board already grouped.
5. Branch suggestions are automatic: the resplit board opens with the suggested grouping and names instead of one branch per commit; "One branch per commit" resets it. A branch whose commits fall into independent groups gets a hint in the sidebar ("3 independent changes"), which opens the board.

Decided 2026-12-09:
- Layouts are opt-in per repository: without one (the default) nothing is protected and the sidebar keeps one list of local branches.
- End of a period: nothing happens on its own. The sidebar marks an ended period branch that is not merged with Close, which merges it into the integration branch with a merge commit and then starts the current period's branch.
- Feature branches in a time-boxed layout start from the current period branch (from the integration branch when there is none yet) and merge back into it.
- All three auto brancher triggers. "Commit to new branch <name>" is the main button on a protected branch; "Commit to <branch> anyway" is a smaller second one.

Built as planned, with these details: the resplit board's "Move the commits off <branch>" moves the source branch back to where it left the base in the same undoable step, and is refused for pushed commits or when uncommitted changes touch the files involved; Promote creates a target branch that does not exist yet from its source; the sidebar's "N changes" hint checks at most 12 branches of 2 to 40 commits, cached by tip.

Still open from M15:
- Co-change history as a weak link: worth the cost of reading `git log` on large repositories, or left out.

### M17: local model for commit messages

After M13's rule-based messages have been in use: an optional small local model (embedded llama.cpp with a 0.5B to 1.5B code model, downloaded once on first use, CPU only, offline). It rewrites the rule-based summary of the staged changes into a commit message. Off by default; the rule-based suggestion stays the fallback.

Cancelled 2026-12-19: moved to M53, step 4. Models wait for the analysis cycle (M47) and come smallest first.

## Phase 5: one commit button (proposed 2026-12-10)

### M18: commit splits and branches in one step

Why: splitting and branching currently live in different places, each with its own rules. "Split into commits..." opens the split dialog, which has its own Branch fields and Suggest branches. The commit box asks `nesting::commit_target` where a single commit goes. A protected branch swaps in "Commit to new branch". The resplit board and the sidebar hint group commits with `autosplit::depends`. "Does A build on B" is worked out twice (`blocks::edges` for blocks, `autosplit::depends` for commits), and there are three ways to write commits and move refs (`commit_all` then `place`, `commit_to_branch`, `resplit::create`). After this milestone there is one engine and one entry point: the Commit button.

Decided 2026-12-10:
- One click on Commit both splits and branches. When the result is one commit on the checked-out branch with nothing left out, it commits straight away. Otherwise a review sheet opens and one Confirm does everything as one undoable step.
- Parent branches, layouts with protected branches, staggered dates and merge-back are kept, as inputs to the engine and as options on the review sheet.
- The old splitter and auto brancher are not rewritten in place. They stay on `legacy/splitter-v1`, and on the M18 branch they are deleted once the new engine replaces them.

Assumed until confirmed: Commit works from what is staged, or from all uncommitted changes when nothing is staged.

#### The flow

```
[ Commit ] --> engine: units --> evidence graph --> commits --> branch per commit
                                                                   |
               one commit, current branch, nothing left out? --yes--> commit now
                                                                   |no
                                                     review sheet --Confirm--> executor (one undo step)
```

1. **Commit button.** The summary field becomes optional: if it is empty, each commit gets a generated message. A typed summary goes to the commit with the most changed lines. The button text says what will happen: "Commit 3 files", "Commit as 3 commits", "Commit to new branch feat/search" or "Commit as 3 commits on 2 branches". The reason is shown under it on hover. "Commit later" (M14) stays and queues the reviewed plan.
2. **Review sheet** (replaces the split dialog and the commit target dialog). There is one lane per target branch. The checked-out branch comes first, then new branches and existing child branches. Each lane shows its commits in order, and each commit shows:
   - its message (editable);
   - its blocks in the line view, where lines and blocks can be dragged between commits;
   - why it is there ("uses highlightMatch from commit 1", "builds on feat/search's last commit").
   A lane's branch field shows the name from the naming rule, plus where the branch starts and its parent; it can be edited, or the lane folded into the current branch. "Left uncommitted" is a column for blocks without evidence. Options at the bottom: "Merge new branches back into <branch>", "Stagger dates" (the M14 spread fields), and "Everything on <branch>" to turn branching off for this commit. Confirm is blocked while a commit uses something its lane does not have yet, with the reason shown. "Confirm anyway" overrides.
3. **Reshape split.** When Changes is splitting a commit during reshape, the same engine and sheet are used with branching off: every commit stays on the branch being reshaped.

#### The engine (new Rust module `commit_plan/`)

4. **Units** (`units.rs`). Changes are cut into blocks at symbol boundaries with tree-sitter (`symbols.rs` is kept), and each changed line is an atom that can move on its own. This starts from `blocks::build`. The diff realigner (`alternatives`, `realign_ops`) is only brought back if the fixture tests show a need for it.
5. **One evidence graph** (`evidence.rs`). Nodes are units, plus the recent commits of the candidate branches (the checked-out branch's own commits, open child branches, and siblings under the same parent). The "needs" check is the same for both kinds of node, so "this block uses that block" and "this block builds on that branch's commit" give the same answer:
   - a unit uses a name another node defines or changes (definitions and references from tree-sitter nodes, not word matching against a keyword list);
   - it edits lines another node added, or lines right next to them;
   - it is a manifest and its lockfile, a move (removed lines reappearing), or the same rename.
   Weak hints (same file, same folder, a test named after a file) only order commits and break ties.
6. **Commits** (`split.rs`). This is one rule instead of the special cases added in `ea5cf46`: cut as finely as possible such that every commit builds on the commits before it. Then:
   - a unit used by only one other unit joins it (helpers go with their caller);
   - a unit with no links joins the commit that already has other changes in its file;
   - commits are ordered so that what a commit needs comes earlier.
   Formatting-only and comment-only units still gather into their own commits. Messages come from `suggest.rs` as now.
7. **Placement** (`placement.rs`) is the only place that picks branches. For each commit, in order:
   - it needs a commit or unit already placed on a lane: same lane;
   - it builds on the checked-out branch's own commits, and the branch is not protected: current branch;
   - it builds on an open child or sibling branch: that branch;
   - otherwise a new branch from the naming rule. It goes under the checked-out branch when that branch has children (an epic), next to it under its parent when it is a feature with work of its own, or from the integration branch of the layout or the default branch.
   - When the checked-out branch is protected by the layout, rule 2 never applies. When `gm-branch-off` is false, everything stays on the current branch. A fresh branch with no commits or children keeps its first story, as now.
8. **Executor** (`execute.rs`) is the only writer. It writes each commit from a temporary index with `commit-tree`, copies commits onto their branch starts with `merge-tree`, then creates all branches, records parents and moves the checked-out branch in one `update-ref` transaction and one undo entry. It handles merge-back and staggered dates. Without merge-back, it takes the changes of other branches out of the work tree (`reset --keep`, refused rather than overwriting). It replaces `autosplit::commit_all`, `drafts`, `resplit::place`, `nesting::commit_to_branch` and `commit_to_new_branch`.

#### Other places that use the engine

9. **Resplit board** (commits that already exist) keeps its screen, but "Suggest branches" and the grouping it opens with come from `evidence.rs` and `placement.rs`. "Move to branches" on a protected branch and "Turn its commits into child branches" are kept and go through the executor.
10. **Sidebar hint** ("3 independent changes") uses the same grouping.

#### What goes away

- The "Split into commits..." button, `SplitDialog.vue`, the commit box's `toNewBranch` and `toChild` paths, and "Commit to <branch> anyway" (now "Everything on <branch>" on the sheet).
- `autosplit.rs`; the grouping and edge code of `blocks.rs` (what survives moves into `commit_plan/`); `nesting::commit_target` and `commit_to_branch`. The parent storage in `nesting.rs` stays.
- Commands `split_propose`, `split_message`, `split_commit`, `split_branches`, `suggest_branches`, `commit_target`, `commit_to_branch` and `commit_to_new_branch` become `commit_plan` (propose), `commit_plan_message` and `commit_plan_apply`.
- Kept as they are: `symbols.rs`, `suggest.rs` messages, `branching.rs` (naming, default branch, layouts), and resplit's in-memory pick and merge helpers.

#### Where it stands (2026-12-10)

Done: steps 1 to 5, and the resplit board's "Suggest branches" and the sidebar hint now group with `commit_plan::suggest_branches`. `autosplit.rs`, `blocks.rs`, `nesting::commit_target`/`commit_to_branch`, `changes::commit_to_new_branch`, `resplit::place` and their commands are gone. 15 fixture tests cover grouping, references, placement, the executor and undo. HOW-TO-USE, README and the `changes`, `review` and `layout-at-work` screenshots are updated.

Changed after trying it (2026-12-10): splitting moved off the Commit button. Commit writes the staged selection as one commit and only picks its branch (`Options::one_commit`), with "Commit to <branch> instead" below it when it goes elsewhere. Below it, after an "or" rule, a plain full-width button runs the full split and opens the review sheet; its text says what the split would do ("Commit as 3 commits on 2 branches..."). "Suggest stage" above the file list stages only the first commit of the split, from every change (`commit_plan::suggest_stage`), and fills its message. Also fixed: Stage all failed on deletions that were already staged (`git add` gave "pathspec did not match").

Kept as it was:
- `CommitTargetDialog.vue` is the Move/Copy to branch dialog for one commit, not the auto brancher.
- Commits on the checked-out branch alone go through `git commit`, so hooks run. Commits to other branches are written with `commit-tree`, which runs no hooks (as the old splitter did).

Still open:
- "Commit later" queues what is staged with the typed message, not the reviewed plan.
- The resplit board writes through `resplit::create`, not the executor.
- Not tried in the desktop app against a real repository yet; only tests and the browser build with demo data.

Cancelled 2026-12-19: the first two moved to M46, the desktop check to M39.

#### Order of work, on branch `M18`

1. Engine types and `units.rs`. Port the behaviour tests from `fixture_tests.rs` (what a split or a placement should be), not the ones that test old internals.
2. `evidence.rs` with tree-sitter references, then `split.rs`. Tests: the Card case, helpers with their caller, Vue component kept whole, manifest and lockfile, rename across files.
3. `placement.rs`. Tests: protected main, epic with children, fresh branch, feature with work, branch-off off.
4. `execute.rs` with undo. Tests: one commit, several commits on one branch, branches without merge-back (work tree check), merge-back, staggered dates.
5. Commit button and review sheet in the UI, mock IPC for the dev fixture. Delete the old UI.
6. Resplit board and sidebar hint on the engine. Delete the old modules. Update `HOW-TO-USE.md`, README and the screenshots (`split` becomes `review`).

## Phase 6: UI overhaul (proposed 2026-12-11)

### M19: components, Pinia stores, strings in i18n

App.vue had grown to about 2,000 lines with about 60 refs, 17 dialog flags and every action handler; data went down as props and back up as emits. M19 reworks the UI without changing what it does or how it looks. The old UI stays on `legacy/ui-v1`.

Rules:
- Stores own the state and the actions. Components read stores and call their actions; a feature component takes a prop only to say which item it shows (`BranchRow :branch="b"`).
- Emits only on generic `ui/` primitives (`v-model`, `close`, `select`). Feature components and dialogs never emit `done`, `error` or `changed`; they call `repo.refresh()` and `notices.say()` themselves.
- Boxes in boxes (decided 2026-12-12; a rule of thumb, not a law). A component is either a box, which holds only other components and text, or one computed element. Every element that does or shows something of its own (button, badge, dot, tag, link, field, row) is its own component, even when it is used once: it can be reused elsewhere, in this project or another, and a later pass deduplicates. Pure layout wrappers stay markup inside the box. Styles move with their component.
  - Example: the commit header (subject, body, author, date, hash, parents, Reshape from here) is the box `CommitHeader`, holding `CommitSubject`, `CommitBody`, `CommitMeta` with `CopyHashButton` and `ParentLinks`, and `ReshapeFromHereButton`.
  - Example: the branch list in the sidebar is the box `BranchList`, holding `LocalSection`, `RemoteSection` (one per remote) and `StashSection`; each section holds a `SectionHeader` (with its `+` button) and rows; a `BranchRow` holds its name, indent and fold toggle, `PrBadge`, `ChecksDot`, `AheadBehind` and `StatusTag` (merged, stale).
- This applies to the whole UI, dialogs included. Only the structure changes: what the app does and how it looks stay the same.
- No user-facing string literals in `.vue` or `.ts`. Git commands shown on hover stay literal.

Stores (`src/stores/`, setup style): `repos`, `repo`, `github`, `settings`, `history`, `changes`, `operations`, `queue`, `ui`, `dialogs` (one typed request in place of the dialog flags; `confirm()` returns a promise), `notices`. A `usePersisted` helper replaces the scattered localStorage calls.

Folders (`src/components/`): `ui/`, `app/`, `toolbar/`, `banners/`, `sidebar/`, `history/`, `changes/`, `diff/`, `queue/`, `settings/`, `dialogs/` (one subfolder per dialog, the large ones split up), and `src/menus/` reading the stores.

i18n: `vue-i18n` (composition mode), English only for now, `src/locales/en/<namespace>.json` per folder, type-checked keys, vue-i18n plurals. Strings move with their component, so each file is touched once. Messages that come back from the Rust side stay English for now (follow-up: codes and parameters).

#### Order of work, on branch `M19`

Each step leaves the app working; checked with `pnpm build`, the dev preview on mock IPC and `scripts/doc-screenshots.mjs` (class names used there stay).

1. Done: foundations: Pinia, vue-i18n, `usePersisted`; `settings`, `notices`, `repos`, `repo` stores; App.vue reads from them.
2. Done: `dialogs` store and `DialogHost`; every dialog opens and finishes through the stores; confirm is `await dialogs.confirm()`. Also the `operations`, `ui`, `github`, `queue`, `history` and `changes` stores. The dialogs are still one file each: they get their boxes in step 9.
3. Done: menus to `src/menus/` on the stores, opened through the `menu` store and `MenuHost`.
4. Done: sidebar and commit detail in boxes, the first example of the box rule; checked by the maintainer before the rest.
5. Done: rest of history: graph, work tree detail, preview (state in the `history` store).
6. Done: app shell: toolbar and its buttons, repo and branch switchers (`ui/Dropdown`), banners, welcome, folder drop; App.vue is a box.
7. Done: changes and diff (no `defineExpose`). Staging and the commit plan are in the `changes` and `commitPlan` stores; a diff shares its state with its parts through `useDiff`, the file tree through its own context.
8. Done: settings and queue, with the `settingsForm`, `profiles` and `queue` stores.
9. Done: dialogs in boxes, one folder each. A dialog provides its state to its parts through a small context (`dialogContext`: `create(request)` returns a reactive object, the parts call `useX()`); `dialogTask` gives busy, error and run. Every dialog is built from `ui/dialog/`: `DialogFrame` (backdrop, size, Escape), `DialogHeader`, `DialogFooter` (start, note and buttons) and `DialogError`; `DialogShell` puts them together for the plain ones. Shared fields and lines are in `dialogs/shared/`.
   - Spacing rule: a shared part puts its own margins and padding in `:where(...)`, so they have no specificity and the box that places it can change them with a plain class.
10. Done: last pass. No raw strings left (dates and relative times in `time.json`, the context menu, the branch-name examples in Settings); old files deleted; `DragGhost` in `app/`. Type check, build and `scripts/doc-screenshots.mjs` pass with every selector; the screenshots differ from `docs/images` only by newer mock data and features (branch tree, toolbar order, the children option in Resplit), so they were not replaced.

## Phase 7: execution (approved 2026-12-11)

The feature set is complete for daily work. Phase 7 is about how the app does what it already does, compared with four clients: Git Revenge (big repositories, clone options), GitVolt (forge integration, worktrees, refresh), Fork (the graph look, the keyboard) and GitKraken (sidebar, integrations). The new things are few: forge sections in the sidebar (pull and merge requests, pipelines, releases), worktrees, tags, clone options, and a command palette with search. No tabs, repository groups or workspaces: one repository per window, and account profiles stay the only grouping (decided 2026-12-11).

Findings (2026-12-11, from gitrevenge.com/docs/guide and GitVolt's README and ARCHITECTURE.md):

| | Git Manager now | Git Revenge | GitVolt |
|---|---|---|---|
| Graph load | one `git log` of 5,000 commits, laid out in full | loads just ahead of the scroll position; first 2,000 rows of a partial kernel clone in 0.21 s | 2,000 by default, "Load older commits" adds more; last walk cached per repo, keyed by tips |
| Outside changes | refresh on window focus | file watcher, shown within about a second | watcher on the open repo only: `.git`, refs, tracked folders; 150 ms debounce, at most 1 s; degrades past 20,000 folders |
| Background fetch | none | none | every 60 s (`fetchIntervalSecs`), only while no write runs |
| Forge | GitHub; open PRs plus one check-runs call per PR, at most every 2 min on focus | none: web links only | GitHub, GitLab, Forgejo; ETags, fail fast until the rate-limit reset, disk cache; running pipelines polled every 20 s, backing off to 2 min |
| Avatars | toolbar and PR authors | initials | forge avatars or Gravatar, cached on disk |
| Lanes | topological order, S-curves, no fixed trunk column | trunk keeps the left column, idle lines packed to the right | trunk pinned to lane 0 |
| Partial clones | not handled: a read can download blobs one by one | reads run with `GIT_NO_LAZY_FETCH`; many missing files are fetched in one batch after asking | (not covered) |
| Reads | git CLI | git CLI | gitoxide in process; git CLI for writes; reads with `GIT_OPTIONAL_LOCKS=0` |

Fork and GitKraken (2026-12-11, from git-fork.com release notes and blog, help.gitkraken.com; Fork Mac 2.72, Windows 2.24, GitKraken 12.7.1):

| | Fork | GitKraken |
|---|---|---|
| Stack | native per platform: WPF/.NET on Windows, Swift/Cocoa on Mac | Electron |
| Git | bundled git CLI (2.56.0), picked per install; an Activity Manager lists every git command it ran with its output | all operations through a git executable since 12.7.0 (bundled 2.56.1); before that partly a built-in library |
| Graph load | not documented | "Initial commits in graph" (at least 500) plus lazy loading, or "Show all commits" (warned as slow) |
| Graph look | branch labels in their lane colours; merges fold by click or ←/→, "collapse all" in the menu, folded state kept per repo | Branch/Tag column left of the graph; hovering a branch highlights its commits; one WIP row per worktree with changes |
| Refresh | on focus (no watcher documented) | not documented |
| Background fetch | every 10 minutes; skipped while another fetch runs | 0 to 60 minutes, 0 off |
| Avatars | GitHub by default (also for noreply addresses), Gravatar otherwise | the connected forge's, else Gravatar; initials as an option |
| Forge auth | OAuth app per forge (GitHub, Bitbucket, GitLab and GitHub Enterprise self-hosted, Gitea) | OAuth through their own service, tokens refreshed automatically; self-hosted with a token |
| Undo | reflog recovery, temporary backup branches during rebase | Undo/Redo of the last action only (checkout, commit, discard, delete branch, reset, rebase) |
| Finding things | Quick Launch (Ctrl+P) with fuzzy search over commands, branches and files; quick checkout; commit search by message, author, path and diff; "filter by active branch"; hide and pin branches | Command palette (Ctrl+P); left-panel filter that takes `origin/main`; sections collapse, resize, hide, and maximize on double-click |
| Safety | rebase, cherry-pick and revert say beforehand whether they will conflict | — |
| Heavy work | stage, unstage, discard and worktree removal on a background thread; large untracked files not diffed until asked | `git maintenance run` from the palette |

What this changes in the plan:
- Both moved to, or stayed on, the git CLI; GitKraken dropped its library for the CLI in December 2026. The CLI decision stands, and gitoxide is less likely than the M24 note suggests.
- Background fetch defaults to 10 minutes as in Fork (M24).
- Graph details from both go into M21 (hover highlight, ←/→ folding, double-click a label to check out).
- Sidebar details go into M22 (hide branches, maximize a section on double-click).
- What this app lacks and both Fork and GitKraken make central: a command palette, graph search, keyboard shortcuts and a log of the git commands run. Search and the palette are M20; shortcuts and the git log are M23.

### M20: find anything: branch picker, search, favourites

Needed first (decided 2026-12-12). Modelled on WebStorm's branch popup. Today the toolbar branch picker filters by substring and sorts local branches by last commit, checked-out first.

Branch picker (the toolbar branch button, Ctrl+B):
1. One field on top, "Search branches and actions". Above the branches, the actions with their shortcuts: Fetch, Pull, Push, Commit, New branch, Check out tag or commit. Typing filters actions and branches together.
2. Groups: Recent (the last 5 branches checked out, from the HEAD reflog's `checkout: moving from A to B` lines), Local, Remote (per remote), Tags. Each folds; while searching, empty groups hide and folders open.
3. Favourites first in Local. Default branches (the M16 default branch, `origin/HEAD`, and `main`, `master`, `develop` where present) start as favourites with a filled star. The star toggles on hover for any branch, and a default branch can be unstarred. Favourites are kept per repository.
4. Sorting, one setting for the picker and the sidebar: Recently used (reflog checkouts, then last commit; the default), Recently committed (`--sort=-committerdate`), Name.
5. Names with `/` form folders (`feat`, `docs`) that fold; a folder sorts by its newest branch.
6. A row: branch icon or star, the name with the matched letters bold, ahead and behind (↑2 ↓1), the upstream on the right in muted text, and › opening the branch menu as a submenu (today's items; M21 restyles the menu). Enter checks out, → opens the submenu, Esc closes.

Search everything (Ctrl+P):
7. One field over actions (every menu item; each variant its own entry), branches, tags, stashes, commits (message, SHA, author), files in HEAD (Enter opens in the IDE), recent repositories and settings. Results come in groups with a header per kind, the best 5 of each and "N more". Recently picked results rank first.
8. Matching: fuzzysort over names in the UI (`fsrc` finds `feat/src`), shared by the picker, the palette and the sidebar filter. Commits are searched in Rust: 7 or more hex digits are tried as a SHA (`git rev-parse --verify`), and the text goes to two `git log --all -i -n 50` calls, `--grep` and `--author`, merged. The search runs 150 ms after the last key and cancels the one before.
9. Picking a commit selects it in the graph (loading up to it), a stash selects it in the sidebar (its graph row once M21 is in), a file opens in the IDE, an action runs.

Graph search (Ctrl+F, in History):
10. Message, author, SHA, and `path:` for files. Matches are marked in the graph; Enter and Shift+Enter go to the next and previous. Matches older than the loaded commits load the graph up to them (a larger limit until M24, then its pages). Searching inside diffs (`-G`, as Fork does) is a slower option, off by default.

Components follow the M19 box rule: a search field, a result group, a result row, a branch row, a favourite star and an ahead/behind badge, each its own small component; a `search` store (query, results, recent picks), with favourites and sorting in the branch data's store.

#### How others build it (research 2026-12-12)

- WebStorm (help pages; the source has moved in the repository and was not read): Recent holds up to 5 recently checked-out branches; groups Recent, Local, Remote, Tags; favourites always on top, the main branch starred from the start, the star toggled by hover-click or Space; the gear offers Group by prefix, Show recent branches, Show tags; Ctrl+F returns to the field; incoming and outgoing commits as arrows.
- GitHub Desktop (`app/src/lib/git/reflog.ts`, `app/src/ui/branches/`): recent branches come from `git log -g --no-abbrev-commit --pretty=oneline HEAD -n 2500 --`, each line matched for `checkout: moving from A to B` and `renamed`, a renamed branch's old name dropped, newest first without duplicates. Groups Default branch, Recent, Other; a group with no match hides with its header. Filtering uses fuzzaldrin-plus, each score divided by the query's score against itself (0 to 1), sorted by score within each group, highlights from the match positions; when the selected row is filtered out, the first row is selected.
- VS Code's `fuzzyScorer.ts` (the scorer behind quick open): +1 per matched letter, +1 same case, a consecutive run adds `min(n,3)×6 + max(0,n−3)×3`, +8 at the start, +5 after `/` or `\`, +4 after `-`, `_`, `.`, space or `:`, +2 for a camel-case capital. A prefix match on the label beats any other label match. Words separated by spaces must all match; a quoted query must match as one piece. Ties go to the shorter label, then the shorter matched span.
- fzf: the same idea with gap penalties (−3 to open a gap, −1 per letter) and a doubled bonus on the first letter.
- Libraries: fuzzysort (about 6 KB, positions, ranking undocumented), uFuzzy (about 7.5 KB, words in any order), microfuzz (2 KB). All are far faster than needed for a few thousand names; ranking is what differs.
- Not read: VS Code's checkout picker and `git.branchSortOrder` (GitHub rate-limited the files), and the WebStorm source.

#### How it fits this app

- Branch data: `branches::list` already gives each branch its last commit time, ahead and behind, upstream and whether it is checked out, and `BranchInfo` has the default branch (M16) and `origin/HEAD`'s target. Missing: when each branch was last checked out, and tags as a list (tags reach the UI only as graph labels).
- The sidebar already folds `/` folders and nests branches under parents (`src/branchTree.ts`, WebStorm-style), with folded state kept in `folded-branches` (one key for all repositories). The picker reuses `branchTree` without parent nesting; sorting becomes a comparator passed into it, so the sidebar gets the same order.
- Matching: fuzzysort as a dependency (decided 2026-12-12: matching and ranking are hard to get right, and an existing module beats our own; the same goes for later milestones). A thin `src/fuzzy.ts` wraps it: prepared targets cached per list, highlight positions, and a small boost for favourites and recent use. The same wrapper serves picker, palette, graph search and the sidebar.
- Storage: favourites and the sort choice are UI state, kept with `usePersisted` (M19): `favourites:<repo path>` holds only what differs from the defaults (stars added, default branches unstarred), so a renamed default branch is starred without a migration.
- Actions: the menus in `src/menus/` are per item (branch, commit, stash). Global actions (fetch, pull, push, commit, stash, new branch, reshape, clean up, open in the IDE, settings, switch view) get one list in `src/menus/app.ts` with label, git command, shortcut and run; the picker and the palette read it. Icons and variants come with M21.
- Checkout of a tag or commit: `commits.rs` already has `git switch --detach`; the picker reuses it.
- Keys: `src/shortcuts.ts` holds the keymap in one place (Ctrl+B, Ctrl+P, Ctrl+F; M23 added the rest). Every shortcut uses Ctrl, so it also works in text fields.
- Refresh: `repo.refresh()` reloads branches on every refresh, so the reflog read (bounded to 2,500 entries) runs there too; commit search and the file list are only read while the palette is open.
- Tests: Rust parsing gets fixture tests as usual. The matching wrapper and the sort order are TypeScript, which has no tests yet: add vitest as a dev dependency with `pnpm test`.
- Strings go to `src/locales/en/toolbar.json` (picker) and a new `search.json`.

#### Order of work, on branch `M20`

Each step leaves the app working; checked with `pnpm build`, `cargo test`, the dev preview on mock IPC, and on this repository.

1. Rust: `last_checkout` per branch from the HEAD reflog (GitHub Desktop's parsing, renames dropped); `tags` in `BranchInfo` (`for-each-ref refs/tags --sort=-creatordate`, peeled to commits); `search_commits` (a SHA via `rev-parse --verify`, else `git log --branches --remotes --tags -i -F -n 50` once with `--grep` and once with `--author`, merged by date; stashes stay out); `list_files` (`git ls-files -z`). Fixture tests; mock IPC and fixture updated.
2. `src/fuzzy.ts` over fuzzysort, with vitest tests on real branch names from this repo (`fsrc` → `feat/src`, `m19` → `M19` before `m12-docs`, `readme how` → `docs/readme-how-use-5`).
3. Favourites and order: default branches, stars, the sort setting (Recently used, Recently committed, Name), Recent (5 by last checkout, the checked-out branch first), in the store that serves the sidebar; `branchTree` takes the comparator; sidebar Local and Remote follow it.
4. Branch picker rebuilt from boxes: actions on top, Recent, Local, Remote, Tags; star, ahead/behind, upstream, › to the branch menu; while searching one ranked list with the folder shown muted and letters highlighted; gear with Group by folder, Show recent, Show tags; Ctrl+B.
5. Search everything (Ctrl+P): `src/menus/app.ts`, the `search` store, result groups (actions, branches, tags, stashes, commits, files, repositories, settings), best 5 each with "N more", recent picks first, commit search 150 ms after the last key with stale answers dropped.
6. Graph search (Ctrl+F in History): matches marked, Enter and Shift+Enter, older matches load the graph with a larger limit, `path:` via `git log -- <path>`.
7. `HOW-TO-USE.md`, README and screenshots (`branch-picker`, `search`).

### M21: graph and menus: Fork-style rows, metro colours, square bends, stash rows, context menus

The model is Fork's history list (decided 2026-12-11): thin lines, small dots, coloured branch bubbles, merges that fold away, pictures in the author column and not in the graph. Two changes from Fork: 90° bends with rounded corners in place of its curves, and the Vienna metro colours.

1. Lane colours, in this order: red, purple, orange, green, turquoise, brown, pink, light green, blue. Lane 0 (the trunk) is red, like U1. Starting values, tuned for contrast in both themes (dark theme one step lighter): red `#e3000f`, purple `#a762a3`, orange `#ee7d00`, green `#009540`, turquoise `#00a3a8`, brown `#9d6930`, pink `#e5007d`, light green `#8dc63f`, blue `#0072bc`. They replace `--lane-0` to `--lane-7` in `style.css`, and `LANE_COLORS` becomes 9. Changed 2026-12-12 to the colours of Wiener Linien's network map (CMYK, SWOP profile: U1 `#e5332d`, U2 `#a4659d`, U3 `#f07e2e`, U4 `#09925c`, U5 `#058986`, U6 `#93673a`, pink `#f38ea6`, light green `#bdd133`, blue `#0391c7`), each at its OKLab hue with the lightness range halved around 0.60 (dark 0.74), 15 % more chroma, and moved to 3:1 contrast on white (4.5:1 on the dark background) where needed; light `#e50012 #a35a9b #d56600 #008e58 #008784 #98662f #d86885 #8c9c00 #0087ba`, dark `#ff7164 #d084c8 #ff9655 #2abd7c #2bb5b1 #c5905a #ff9bb2 #bfd500 #17b4f5`. An equal lightness for all lanes was tried first and dropped: it turned the pastel lines grey and the brown into a second orange. Changed again 2026-12-13 (on main in `42e51f8`): back to warmer colours sampled from the map, because the compressed lightness made neighbouring lanes too alike and U2 lost its own purple; S-Bahn blue is the vivid `#009fe3`. Light `#cf0c1a #a1669e #e37e14 #0e8e43 #448a92 #976938 #dd99b0 #c0d58a #009fe3`, dark `#f2303c #b98ab6 #ee9335 #2bb673 #5baab3 #bd874e #dd99b0 #c0d58a #26b6f5`. The values come from a JPEG, so they may be a little off the source; still to check in the desktop app that the pink and light green lanes stay visible on white.
2. Lines change column with a 90° bend: a line leaves a node along the node's row, then turns into its lane with a rounded corner (about a third of the row height). Pass-through lines stay vertical. The Rust layout already gives `[from, to]` per half row; `segmentPath` and the draw order (horizontal runs under the nodes) change.
3. Line width and nodes as in Fork: lines about 2 px, a commit is a small filled dot (about 3 px radius), a merge is a ring in its lane colour with a chevron for folding (step 5). The uncommitted-changes row keeps its dashed ring.
4. The default branch (M16 setting, else `origin/HEAD`) keeps column 0. The lane layout reserves it before placing other tips.
5. Folding merges: the chevron on a merge folds the commits that came in only through its second parent (`git rev-list <parent1>..<parent2>`); the lane disappears and the merge row shows "+N". Branch labels inside a folded range move onto the merge row, greyed. The Rust layout takes the set of folded merges and lays out without those commits, so lanes close up. Folded merges are kept per repo; the graph menu has Fold all merges and Unfold all. On a selected merge, ← folds and → unfolds (Fork).
6. Hovering a branch bubble or a sidebar branch highlights that branch's commits and dims the rest (GitKraken). Double-clicking a bubble checks the branch out (Fork).
7. Branch bubbles before the message: a rounded label with the lane colour as border and a light tint as fill. The checked-out branch gets a ✓ and bold text. A remote branch on the same commit as its local one is a small host icon (GitHub, GitLab) in front of the local bubble, not a second label; a remote-only branch is a bubble with the icon inside. Tags get a neutral bubble with a tag icon.
8. The message starts right after the last lane used in its row, as in Fork, so short rows are not pushed right by lanes further down. A small ↩ after the subject means the message has a body.
9. Columns: graph and message, author (picture and name), short SHA, date and time in the locale's format. Column widths can be dragged and are kept.
10. Pictures in the author column only (16 px, round), with initials in a grey circle while loading or when there is none; the detail pane shows a larger one. Finding them without a request per commit:
   - `<id>+<login>@users.noreply.github.com` gives `avatars.githubusercontent.com/u/<id>` with no API call.
   - Other emails: `GET /repos/{owner}/{repo}/commits?sha=<tip>&per_page=100` for the rows in view returns each commit's `author.login` and `avatar_url`. The email-to-login map is saved per repo on disk, so only new emails cost a request. GitLab (after M25): `GET /avatar?email=`.
   - Images go through the M11 avatar cache, for the rows in view only.
   - A setting turns pictures off (initials only). No Gravatar.

#### Stashes in the graph (from GitVolt, decided 2026-12-12)

11. Each stash is a row of its own above the commit it was made on, placed by date among the rows above that commit, with a small box icon in a lane of its own and a dotted line down to its base commit. The message column shows the stash message and, as a muted label, the branch it was made on. The stash's own helper commits (index, untracked files) are never shown. Stashes come from `git stash list --format=%H %P %ct %gs`; the log walk keeps leaving `refs/stash` out.
12. Selecting a stash row shows its files and diff in the detail pane like a commit (against its base, untracked files from its third parent). Its menu: Apply, Pop, Delete, Copy SHA, Copy message, Compare with the uncommitted changes. The sidebar's Stashes section selects the row.
13. A setting hides stash rows from the graph (they stay in the sidebar).

#### Context menus (from GitVolt, in our own look, decided 2026-12-12)

One menu component for every right-click: commit rows, the uncommitted-changes row, stash rows, branch bubbles, and later the sidebar sections (M22) and pull requests (M26).

14. Each item is a line icon on the left (Lucide, already a dependency; one icon per action, the same icon wherever the action appears), the label, and on the right optional variant chips, a small segmented control:
   - Pull: ff-only, rebase, merge. Reset to this commit: Soft, Mixed, Hard. Delete: Local, Remote, Both. Copy SHA: Short, Full. Copy branch name: Local, Remote. Create tag here: Lightweight, Annotated. Cherry-pick and Revert: No commit. Links: the commit, the branch, open in browser.
   - Clicking the label runs the default variant; clicking a chip runs that one. The default chip is drawn as selected; the last variant used becomes the default for that item, kept per repo.
   - A chip that does not apply is greyed, with the reason as its tooltip (Delete Local on the checked-out branch, Remote on a branch without one).
   - Every item and chip has a tooltip in plain words plus the git command it runs ("Copy the full 40-character id"; "Apply the stash and keep it: staged changes come back staged").
15. Submenus for lists (Checkout ›, Create worktree from ›). Groups separated by a line in a fixed order: sync, reset, merge and rebase, branch and worktree, cherry-pick and tag, forge, rename and delete, copy, links, compare, visibility. Items the app does not offer yet are left out, not shown disabled.
16. Keyboard: ↑ and ↓ move between items, ← and → between chips, Enter runs, Esc closes. Destructive items keep the confirmation they have now; only the icon turns red on hover.
17. `MenuItem` in `src/menus/` gains `icon`, `variants` (label, command, hint, disabled, run) and `submenu`. The same definitions feed search everything (M20), where each variant is its own entry ("Reset main to this commit: Hard").

Checked against Fork side by side on this repo (the M18 and M19 merges are a good test), with the demo repo and `scripts/doc-screenshots.mjs` (overview, branch-menu and commit-menu screenshots updated).

Cancelled 2026-12-19: the check of the pink and light green lanes in the desktop app moved to M39.

### M22: sidebar sections, worktrees, tags

The sidebar becomes a stack of sections: Local, Remote, Worktrees, Stashes, Pull requests (Merge requests on GitLab), Pipelines, Tags, Releases. Pull requests shows the open GitHub PRs the app already loads (M5) until M26 fills it in full; Pipelines and Releases appear with M26.
- Header: chevron, name, count, and the section's actions on the right (+, refresh, sort).
- Each open section scrolls on its own, with a drag handle between sections; a collapsed one is a single line. Open/closed and heights are kept per repo (`usePersisted`).
- One filter box at the top filters every section; the counts show matches. `origin/x` finds remote branches.
- Double-clicking a header gives that section the whole height; again restores (GitKraken). Sections can be hidden from the sidebar's menu.
- Favourites and default branches (M20) sit at the top of Local, in M20's sort order. Branches can be hidden (from the graph, with a "N hidden" note at the top of the graph to show them again), as in Fork. "Only this branch" shows the checked-out branch and what it was made from (Fork's filter by active branch).
- Forge sections are hidden for remotes without a forge.
- Every row has the M21 context menu, with "Show in graph" at the end. Worktrees: Copy path, Copy branch name, Copy SHA, Open in file manager, Open in <IDE>. Remotes: Push all tags, Copy name, Copy URL, Open in browser, Use as the main remote, Remove.

Worktrees:
1. Listed from `git worktree list --porcelain`: folder, branch, number of changes, locked or missing.
2. New worktree from a branch or a commit (also in the branch and commit menus); the folder defaults to a sibling `<repo>-<branch>`; a new branch is optional.
3. Opening one switches this window to it; the repository switcher lists worktrees under their repository. No tabs.
4. In the graph, every other worktree with changes gets its own dashed row at its checked-out commit, with its folder name and change count (GitVolt does this).
5. A branch checked out in another worktree is marked, and checking it out here says so before git refuses.
6. Remove with `git worktree remove`; one with changes lists them and asks first. Missing folders are pruned.
7. Commit drafts and the undo log are per worktree.

Tags:
1. Local tags sorted by version (`--sort=-v:refname`); remote tags from `git ls-remote --tags` on each fetch, cached; marks for local-only and remote-only.
2. Create on a commit (commit menu, + in the section): annotated by default with a prefilled message; push one tag; delete locally and on the remote through the undo log.

Status 2026-12-14 (branch `claude/project-thread-25ozhy`, in review):
- Built: the section stack (Local, Remote, Worktrees, Stashes, Pull requests, Tags) with chevron, count and actions in each header; each open section scrolls on its own and keeps at least its header and a few rows; dragging a section's lower edge sets its height, double-click on the edge restores it; open/closed, hidden sections and heights are kept per repository. Clicking a header folds it, double-clicking gives it the whole height and again restores. The sidebar's "..." button and a right-click on any header hide and show sections and restore heights. One filter box over all sections, fuzzy as elsewhere; `origin/x` finds remote branches; counts show matches; folders open while filtering. Pull requests shows the open PRs from GitHub and is hidden without a GitHub remote. Rows of the new sections have menus ending in "Show in graph", and so does the branch menu. Remote names in the Remote section have a menu (Push all tags, Copy name, the GitHub link). Added on request 2026-12-14: dragging a local branch onto a folder of local branches renames it into that folder (`git branch -m M25 claude/M25`, undoable); dropping it on the Local section outside the rows moves it out of its folder. Also on request: double-clicking a branch row switches to it (a branch checked out in another worktree opens that worktree; a remote branch checks out its local branch), and the branch menu has "Pull without switching" for a branch that is not checked out: it fetches and fast-forwards the branch to its upstream (`git fetch` + `git update-ref` with the old value, undoable), and refuses when the branch has its own commits or is checked out in another worktree.
- Worktrees built: 1 (list with changes, locked and missing), 2 (New worktree from the branch, commit and tag menus and the + in the section; folder `<repo>-<branch>` next to the main one; a new branch is optional, and required when the branch is checked out already), 3 (double-click or "Open in this window" switches the window), 5 (a branch checked out elsewhere has a folder mark; its menu offers "Open worktree" instead of Switch, and `switch_branch` refuses with the folder named before git does), 6 (Remove lists the changes and asks before `--force`; locked ones are refused; missing ones are forgotten with `git worktree prune`), 7 (drafts are keyed by folder path and the undo log lives in the worktree's own git dir, so both are per worktree already).
- Tags built: 1 (local tags by version, newest first; `git ls-remote --tags` after each Sync and full background fetch and on the section's refresh button, cached in `<git dir>/git-manager/remote-tags.json`; marks for local only, remote only and a tag that points elsewhere on the remote), 2 (Create from the commit menu and the +, annotated by default with the message following the name, the next patch version suggested; push one tag or all; delete locally through the undo log, delete on a remote after a confirmation that says it cannot be undone and keeps the local tag).
- Left for a follow-up, because they change how the graph is loaded and laid out, which M24 is reworking: hiding branches from the graph with the "N hidden" note, "Only this branch", and the dashed rows of other worktrees in the graph (worktree item 4). Also left: listing worktrees under their repository in the repository switcher (toolbar is being restyled in parallel), Copy URL for remotes without GitHub, "Use as the main remote" and "Remove" for remotes. Pipelines and Releases come with M26.

Cancelled 2026-12-19: everything left here moved to M43.

### M23: shortcuts, git log, conflict check

Fork and GitKraken both lean on the keyboard. The pickers and search are in M20; this makes the remaining actions reachable from the keyboard and shows what they ran.

1. Shortcuts: fetch, pull, push, commit, stash, new branch, select HEAD (Ctrl+0), switch Changes and History, open in the IDE, show or hide the detail pane. Settings lists them with M20's Ctrl+B, Ctrl+P and Ctrl+F; no rebinding.
2. Git log: a panel listing the git commands the app ran this session (the last 1,000, as GitVolt keeps) with time, duration, exit code and output, like Fork's Activity Manager. A failed operation's notice links to its entry. Credentials and tokens in URLs are masked. Changed 2026-12-14: the Rust backend is getting rotating log files (separate branch, in progress), so the panel builds on that log instead of keeping its own record: the backend logs each git command with the fields above, and the panel shows those entries. Earlier sessions then stay readable after a restart, and "Open log folder" gives a file to attach to a bug report. Masking happens once, where the entry is written. Open: whether the panel reads the files or a ring buffer the logger fills next to them.
3. Conflict check before acting (Fork): reshape, move and copy commits, cherry-pick and revert first run their steps in memory with `git merge-tree --write-tree` and mark the ones that would stop on a conflict, as "Update from main" already does.

Built 2026-12-14 (branch `claude/project-thread-81iryd`):
- Shortcuts: `src/shortcuts.ts` holds the whole keymap. Keys follow WebStorm where it has the action: Ctrl+K commit, Ctrl+Shift+K push, Ctrl+T pull; then Ctrl+Shift+F sync, Ctrl+Shift+S stash, Ctrl+Shift+B new branch, Ctrl+0 select HEAD, Ctrl+1/2/3 Changes, History, Queue, Ctrl+L git log, Ctrl+Shift+O open in the IDE, Ctrl+J show or hide the detail pane. Each runs the same entry of `appActions()` as the picker and the palette, so a disabled action says why instead of running. Settings has a Shortcuts section that lists them; no rebinding.
- Git log: decided to read the ring buffer the logger already fills (`git::history()`, the last 1,000 calls, masked once where they are written) rather than parse the files; the files stay for earlier sessions and "Open log folder". The panel is a view in place of the main panes (Ctrl+L, the palette, or "Show in git log" on an error), not a sidebar tab, so the sidebar keeps its three tabs. Filters: this repository only (default), hide reads, text. The error bar links to the last command that changed something and failed within 5 seconds before the error; errors the app raises itself get no link.
- Conflict check: `precheck.rs` runs each step as the three-way merge git would (`merge-tree --write-tree`, with `commit-tree` so the next step can build on it) and stops at the first conflict, since later steps depend on how it is resolved. Move and copy mark conflicting branches in the dialog and in the drop menu; a move whose later commits would no longer apply says so before anything runs. Revert lists the files in its confirmation. Reshape marks the step it will stop on, checked again 250 ms after each change. Copy onto the checked-out branch and revert only warn (they stop for the IDE); in-memory moves and copies are refused up front, as the backend would refuse them anyway.
- Not done here: the undo gap. In-memory operations (move, copy, resplit, redate, the commit plan) move refs first and write the undo entry after, so a crash in between leaves a change that Undo does not know. A fix is a write-ahead entry (written before the refs move, reconciled on the next load by comparing each ref with its before and after), which touches every caller of `undo::record` (17 places); it does not fit the conflict check and is left for its own change. Reshape, merge and other work-tree operations are not affected: `pending.json` is written before they start.

Cancelled 2026-12-19: the undo gap moved to M41.

### M24: speed on big repositories

Measured on this repo, a mid-size public repo (about 50,000 commits) and a partial clone of the Linux kernel. Targets: graph on screen within 300 ms of opening, an outside commit visible within 1 s, the sidebar's forge data from cache within 100 ms.

1. Measure first: `scripts/bench` times each IPC call (log, layout, status, branches, numstat) on the three repos. Whether to read through gitoxide (GitVolt) is decided from these numbers; the default is to stay on the git CLI. **Done 2026-12-14:** `scripts/bench <repo>...` (the app binary with `--bench`) runs each read the app makes when a repository opens, five times, and prints the fastest and median time with the git calls behind each step. Measured on git/git (86,674 commits) and a `--filter=blob:none` clone of the Linux kernel (1.5 million commits), 4-core Linux container:

   | | before, fresh clone | before, with a commit-graph file | after |
   |---|---|---|---|
   | Linux: graph, first rows | 18.4 s (5,000 rows) | 3.9 s (5,000 rows) | 0.49 s (2,000 rows) |
   | Linux: sidebar branches | 32.7 s | 0.07 s | 0.10 s |
   | Linux: next 2,000 rows | (all again) | (all again) | 0.39 s |
   | Linux: refresh, nothing moved | 18.4 s, 10.9 MB to the UI | 3.9 s, 10.9 MB | 0.21 s, no rows |
   | git/git: graph, first rows | 1.4 s (5,000 rows) | 0.42 s (5,000 rows) | 0.46 s (2,000 rows) |
   | git/git: sidebar branches | 1.8 s | 0.05 s | 0.05 s |
   | git/git: refresh, nothing moved | 1.4 s, 10.6 MB | 0.42 s, 10.6 MB | 0.11 s, no rows |

   Medians of five runs. What was slow was git walking the whole history, not the CLI: `--topo-order` and `for-each-ref --merged` without a commit-graph file, and old tags as walk starts. So the app stays on the git CLI; gitoxide is not needed for this. The first graph page is still above the 300 ms target on the two big repos: about half is `git status` for the uncommitted-changes row (run alongside) and the check for tags outside the branches.
2. Paged graph: first page of 2,000 commits, the next when scrolling near the end, searching, or jumping to a commit. The lane layout carries on from its saved lane vector instead of starting over. The last walk is cached per repo, keyed by the ref tips; a refresh that moved no ref reloads only the uncommitted-changes row. **Done 2026-12-14** (`graph::page`): the frontend sends the key and count of the rows it holds and gets only rows after them; a refresh that moved nothing gets none, and a change to the uncommitted row, folds or stashes lays the cached commits out again without asking git. Pages load 200 rows before the end of the list. Graph search ("N older"), a branch clicked in the sidebar and a commit picked in search everything load pages down to the commit. Two things are only as complete as the loaded pages: a folded merge's count of hidden commits, and the greyed labels it takes from them. Also done:
   - Tags that HEAD and the default branch already contain are no longer walk starts (old tags made `--topo-order` read the whole history: 3.6 s instead of 44 ms on Linux); other tags still are.
   - The commit-graph file is brought up to date once per session per repository, in the background (`git commit-graph write --reachable --split`; 21 s once on Linux, 1 s on git/git), unless the clone is shallow or `core.commitGraph` is off. A fresh clone has none, and the app's background fetches start no maintenance. New 2026-12-14, not in the plan before: it writes a file in `.git/objects/info`, as `git gc` would.
3. File watcher (`notify` crate) on the open repo: `.git` (HEAD, index, refs, packed-refs, operation files) and the work tree, without `.git/objects` and ignored folders. 150 ms debounce, at most 1 s while events keep coming. A ref change reloads graph and sidebar; a work-tree change reloads status only. Past 20,000 folders it falls back to refresh on focus, as now. **Done 2026-12-14** (`watch.rs`), except the 20,000-folder fallback: when the watcher cannot start (the system's watch limit, say) the app reloads on focus only.
4. Reads run with `GIT_OPTIONAL_LOCKS=0`, so they never fight the IDE or a terminal over `index.lock`. **Done 2026-12-14:** every git call runs with it; it also keeps the app's own reads from waking the watcher.
5. Background fetch: every 10 minutes by default, as in Fork (setting, 0 turns it off), only while the window has focus, no operation runs and no other fetch is running, with `--prune`. **Done 2026-12-14** (`autosync.rs`, `useAutoSync`), with a quick check on top: on focus and every minute, `git ls-remote --heads` compares each remote's branch tips with `refs/remotes`, and only remotes that moved are fetched, so a pull request merged on GitHub shows up within seconds. Background fetches skip while an operation runs, `index.lock` is held or another fetch runs; they write no `FETCH_HEAD`, start no auto-maintenance and open no sign-in window. The Settings value is in minutes; 0 turns the quick check off too.
   Decided 2026-12-14: Fetch and Refresh are one Sync button (fetch every remote, reload, PRs and checks), since the app keeps itself current and the split asked the user to know which one talks to the remote. Pull and Push stay separate because they move the branch.
6. Shallow and partial clones (also needed by M27): reads run with `GIT_NO_LAZY_FETCH=1`. A missing file shows "Not downloaded" with Download in the preview; when many are missing (a large commit preview, the commit engine's symbol reads), they are fetched in one batch after asking. The shallow edge from `.git/shallow` is drawn as a dashed "history stops here" row. **Mostly done 2026-12-14:** reads that show history or contents (`log`, `show`, `diff`, `cat-file` and the like) run with `GIT_NO_LAZY_FETCH=1` (git 2.44 and later; older git downloads as before), operations such as in-memory merges still download. A commit file's preview shows "Not downloaded" with Download, which fetches both sides in one go; the commit panel lists files without renames when finding them would need contents. The oldest commit of a shallow clone has a dashed stub and "history stops here". Not done: asking before a batch download for a large commit preview or the commit engine's symbol reads (they fail as "not downloaded" for now), and the clone dialog that makes such clones (M27).

Cancelled 2026-12-19: the batch download question and the 20,000-folder fallback moved to M44.

### M25: forge layer: GitHub and GitLab

1. A `forge/` module with one interface (pull or merge requests, checks or pipelines, releases, create request, create release, user, repositories, avatars) and two providers: GitHub (REST, plus one GraphQL query for open PRs with `statusCheckRollup`, which replaces the check-runs call per PR) and GitLab (REST v4, gitlab.com and self-hosted).
2. The host type comes from a rule in Settings (host to `github` or `gitlab`); github.com and gitlab.com are built in, and names are never guessed. GitHub Enterprise uses the same rule.
3. Auth stays as decided: the token comes from Git Credential Manager through `git credential fill` and is kept in memory only. GCM signs in to gitlab.com with OAuth and takes a personal access token for self-hosted GitLab. Profiles get GitLab accounts the way they get GitHub ones (`/api/v4/user`).
4. HTTP: one client per account; every GET sends `If-None-Match` (GitHub does not count 304s against the rate limit). When rate-limited, no requests until the reset time; the data stays on screen with its age. A cache per repo on disk shows the last-known state the moment a repo opens.
5. When it asks (open repo only): on open, on focus (at most every 2 minutes, as now), after each fetch and after each forge action; while a pipeline in view runs, every 20 s, backing off to 2 minutes.
6. Labels follow the host: "Create merge request" on GitLab.

Cancelled 2026-12-19: what the status line above leaves for later moved to M45 (GraphQL, publishing to GitLab, GitLab pictures in the graph) and M40 (the `github` names in the frontend); releases were done in M26.

### M26: pull and merge requests, pipelines, releases

1. Pull or merge requests: all open ones for the repository, not only those of local branches. A row shows the author's picture, number, title, draft, checks and review state. Clicking selects its head in the graph (fetching `pull/<n>/head` or `merge-requests/<n>/head` if it is not local). Menu: Check out, Open in browser, Copy link.
2. Pipelines: recent runs on the current and the default branch (GitHub Actions runs, GitLab pipelines) with state, name, branch, duration and age; a spinner while running. Open in browser; Run again on failed ones, after asking.
3. Releases: tag, draft or pre-release, date. New release from a tag: notes drafted from the commits since the previous tag (the PR description builder), saved as a draft; publishing asks first, since it is public.

Built 2026-12-14 (branch `claude/project-thread-4rrf5f`, on top of M22):
- Requests: every open one, also from forks (marked "fork"). Rows show author, number, title, fork, draft, review (approved, changes, waiting; from who was asked plus GitHub's reviews or GitLab's approvals, for the first 20) and a checks dot (found by head commit). Click selects the head in History; when it is not here it is fetched (`git fetch <remote> pull/<n>/head`, GitLab `merge-requests/<n>/head`) to `refs/pull/<remote>/<n>`, outside `refs/remotes` so `--prune` leaves it and it is not listed as a remote branch. The graph walks `refs/pull/*`; heads of closed requests are deleted on the next load. Check out: own branches switch; fork requests become `pr-<n>` (an existing `pr-<n>` is fast-forwarded through the undo log, or left alone if it has its own commits).
- Pipelines: the last 10 runs on the checked-out and on the default branch each, newest 15 shown, with a turning ring while running and the app asking again every 20 s as for checks. Run failed jobs again asks first (GitHub `rerun-failed-jobs`, GitLab `retry`).
- Releases: newest 20; + or "New release from this tag" in the tag menu. Notes are the commit list since the previous tag (`git describe --tags --abbrev=0 <tag>^`, the PR body builder). A tag only here is pushed first, and the dialog says so with the command. GitHub saves a draft; Publish and Delete draft in its menu ask first. GitLab has no drafts, so its dialog says the release is public at once and asks before making it.
- Pipelines and releases failing (Actions or CI off, no access) do not hide requests and checks; the reason shows in the empty Pipelines section.
- Not done: the GraphQL query for open PRs with `statusCheckRollup` (ETags keep the REST calls free), editing release notes after saving, GitLab pipeline durations from the single-pipeline call (the list's created and updated times stand in).

Proposed 2026-12-14: stacked pull requests (a PR per child branch, each targeting the branch below) belong with M34 rather than here.

Cancelled 2026-12-19: editing release notes and the GraphQL query moved to M45; stacked pull requests to M51.

### M27: clone dialog with big-repository options

Git Revenge's layout on the M11 dialog:
1. One dialog: the source (a URL, or a searchable list of the repositories of every signed-in GitHub and GitLab account), the folder (default as now), and a folded Options part with a one-line summary ("Everything", the same as plain `git clone`).
2. Options: History (all, last N commits `--depth`, since a date `--shallow-since`), File contents (all now, or when needed `--filter=blob:none`), Branches (all, or one picked from `git ls-remote --heads`), Folders (all, or picked next `--no-checkout --sparse`), Submodules.
3. Folders step: top-level folders with file counts from `git ls-tree`, and how many files the checkout will write. Check out, or Every folder.
4. Progress in the dialog by phase (receiving, resolving, checking out). Cancel stops git and removes the half-made folder.
5. After the clone the profile is applied, as now. A clone that holds less than the whole repository gets a "This clone" part in the sidebar: Fetch more history (a year, 1,000 commits, all), Download all files (with a size estimate), Change folders, Fetch every branch.

Checked by cloning a large public repo with each option, and by browsing a partial clone without triggering downloads (M24 step 6).

**Built 2026-12-14** (`cloning.rs`, `dialogs/clone/`, `dialogs/completeClone/`, `sidebar/thisClone/`):
- Options part folded under the folder fields, summary line ("Everything, the same as plain git clone", or "last 50 commits · files when needed · only main"), and the full size from the forge list when it says (GitHub `size`; GitLab `statistics.repository_size`, members with Reporter and up). The command under the dialog is built by `src/cloneOptions.ts`, the real one by `cloning::Options::args`; both have the same test cases.
- History limits add `--no-single-branch` unless one branch is picked, since `--depth` alone clones one branch. Submodules follow the other options (`--shallow-submodules`, `--also-filter-submodules`).
- Folders: changed from `--no-checkout --sparse` to `--sparse` alone. A `--no-checkout` clone has an empty index, so `git status` lists every file as deleted until the folders are picked; with `--sparse` the clone is whole at every step (top-level files), and closing the folders step keeps it that way. The step lists top-level folders with file counts (`git ls-tree -r`) and how many files the checkout writes; Check out runs `git sparse-checkout set --cone`, Every folder `git sparse-checkout disable`.
- Progress by phase (connecting, receiving, resolving, checking out). Stop kills git with its helpers (process group on Unix, `taskkill /T` on Windows) and removes the half-made folder.
- This clone (sidebar, only when the clone lacks something; read from the clone's own config and `.git/shallow`, so clones made elsewhere show it too): Fetch more (a year further back than the shallow boundary, 1,000 commits, or `--unshallow`), Download (drops `partialclonefilter` and runs `git fetch --refetch`, git 2.36+; the filter is put back if it fails or is stopped; the estimate is the forge's size less `git count-objects`), Change folders, Fetch all (`git remote set-branches <remote> '*'`). Each opens a dialog with the commands first.
- Checked with unit tests, a fixture test that clones a local repository with every option and completes it step by step, and in the browser build with mock data (`?partial` shows a partial clone). Not yet: a large public repository in the desktop app, and browsing it without downloads, which needs M24 (PR 10).

Cancelled 2026-12-19: the check on a large public repository moved to M39.

Why this order:
- M20 first (decided 2026-12-12): finding and picking branches and commits is needed now. It needs only M19, and it brings the fuzzy matching, favourites and sorting that the sidebar (M22) reuses.
- UI first (decided 2026-12-11): M20 to M23 change what you see and touch and need nothing but M19. The plumbing (M24 speed, M25 forge layer) follows, then the two UI milestones that need it (M26, M27).
- M21: the graph is what you look at most, modelled on Fork. Folding merges touches the Rust layout, which M24 then pages.
- M22 builds the sidebar sections on the refresh the app has now; M24's watcher later only changes when they reload.
- M23 after M20 to M22, so the shortcut list covers their actions.
- M26 needs the forge layer (M25) and the section layout (M22).
- M27 needs GitLab repo lists (M25) and safe reads in partial clones (M24).

## Next: release files (approved 2026-12-15)

### M35: release files: show, attach from disk, the build behind a tag

M26 makes releases with a title and notes, but a release usually exists to hand out built files (installers, archives), and the app cannot show or add them. Projects get those files onto a release in one of two ways, and the app supports both without building anything itself, since every project builds differently:
- **A workflow (the usual way):** pushing the tag starts a CI run on the forge's machines, which builds for each platform from exactly the tagged commit and uploads the files into the release. The workflow is a file in the repository; only its output lands on the release.
- **From this computer:** you build locally and upload the files. Fine for one platform and no signing; the risk is files built from something other than the tag.

The flow the app is built around: the app makes the draft (with the drafted notes), the files arrive in it (from a workflow or from disk), you see them and the build's state, and you publish when everything is there. Publishing stays last: once published, people download it, and with GitHub's immutable releases switched on its files and tag can no longer change.

1. **Show a release's files.** Each release row folds open to its files: name, size, download count, with Download, Copy link and (drafts only) Delete. Both list calls already return them (GitHub `assets`, GitLab `assets.links`), so no extra request. The automatic source archives are not listed as files.
2. **Attach files from disk.** In the New release dialog (a Files field: Add files... and drag and drop) and in a draft's menu (Attach files...). Each file uploads with progress and can be stopped; a name that is already there asks whether to replace it. Optional "Add SHA256SUMS", a checksum file the app writes for the files it uploads.
   - GitHub: `POST` the bytes to the release's `upload_url` (`uploads.github.com`, or `/api/uploads` on Enterprise) with the file's content type; up to 2 GiB per file, 1,000 per release. Replace is delete then upload.
   - GitLab: releases hold links, not files. The file goes to the project's generic package registry (`PUT /projects/:id/packages/generic/<project>/<version>/<file>`), then the release gets a link to it (`POST /releases/:tag/assets/links`, `link_type` package or other). GitLab has no drafts, so in the dialog the files are uploaded before the release is made, and it is never public without them.
   - The HTTP client only sends JSON today: uploads need a streamed body with progress, a long timeout and no ETag cache.
3. **Check what is being uploaded.** Before uploading from disk, the app compares the repository with the tag: if HEAD is not the tag's commit, or there are uncommitted changes, it says so ("these files may not be built from v1.2.0") and asks. A file older than the tag's commit is pointed out too.
4. **The build behind a tag.** A release row (and the dialog after saving) shows the workflow runs or pipelines started by its tag: running, failed (with Run failed jobs again, as in M26) or done, and the files as they arrive. The app asks again every 20 s while a run is going, as it does for checks. GitHub: `actions/runs?event=push&branch=<tag>` (a tag push reports the tag as `head_branch`); GitLab: `pipelines?ref=<tag>`.
5. **Order with a workflow (GitHub).** Draft releases do not start workflows, so a release workflow starts on the tag push. If the tag is pushed before the draft exists, a workflow that makes its own release (tauri-action, GoReleaser and others do) makes a second one. So when the tag is only here, the app saves the draft first and pushes the tag after (M26 does it the other way round today). A tag already on the remote keeps today's order. The dialog says which happens.
6. **Publish asks with the facts.** The publish question lists how many files the release has, and warns when a run for its tag is still going or failed, or when it has no files at all.

Not in M35: running a project's build command from the app; writing workflow files for a project (a link to the forge's docs in the empty Files part instead); signing; editing release notes after saving (still open from M26).

Things the release itself depends on, for the README's release steps rather than the app: version numbers in the project files must match the tag before tagging; unsigned Windows installers warn (SmartScreen) and unsigned macOS apps are blocked unless signed and notarized; file names should carry version, OS and architecture; a self-updating app needs updater files on the release too.

Order of work:
1. Backend: files in `Release` (GitHub and GitLab parsers), with fixture tests from real API answers.
2. Rows fold open to their files; Download, Copy link, Delete (drafts).
3. Streamed upload in `forge/http.rs`, GitHub upload and replace, progress events to the UI.
4. Files field in the New release dialog and Attach files... on drafts, with the check from point 3 above and SHA256SUMS.
5. GitLab: package registry upload plus link; files before the release in the dialog.
6. Runs behind a tag on the release row; the draft-then-tag order; the publish question.
7. Mock data for the browser build (`?release-files`), screenshots, README.

Checked with unit and fixture tests (a stub server for both forges, as in M25), the browser build with mock data, and one real draft release on a test repository on each forge, deleted afterwards. git-manager has no release workflow of its own yet; one with tauri-action (Windows, macOS, Linux, uploading into the draft for the tag) is separate work and the first real test of step 5.

**Built 2026-12-15** (branch `M35`; steps 1 to 4):
- Files: `Release.files` from GitHub's `assets` (uploads still in progress left out) and GitLab's `assets.links` (`direct_asset_url` first; the source archives left out). Release rows fold open to them (name, size; downloads in the tooltip); the fold column shows on every row once any release has files, so names line up. File menu: Download, File link, Delete file... (drafts).
- Upload: `Client::upload` streams the file with its own agent (connect 20 s, write 60 s, read 300 s; the API's 20 s cover a whole request) and a counting reader that reports progress and stops the request when Stop is pressed. GitHub: the release's `upload_url`, replace is delete then upload. Files sent before a failure or a stop stay on the draft. Attaching is refused on published releases.
- Check (point 3): `check_release_files` answers whether HEAD is the tag's commit, whether tracked files have changes (`status --untracked-files=no`, so build output does not count), and which files were last changed before the tag's commit. The dialog shows these as warnings and still lets you attach.
- Attach files... on a draft's menu, and a Files part in New release (GitHub): the draft is saved first, then the files are sent; when they fail, the dialog says the draft is saved and Save draft is disabled. Names already on the release are listed and the button says "Attach and replace". `SHA256SUMS` (sha2) lists the files sent.
- Browser build: the mock file picker answers two builds, the check warns about all three things, and uploads step through progress.
- Tried on real GitHub on 2026-12-15 (a test repository, in the desktop app): a draft with files from New release, Attach files and Delete file all worked.
- GitLab (step 5): New release shows Files too. The files go to the generic package registry first (`PUT /projects/:id/packages/generic/<project>/<tag>/<file>`; names, versions and files keep letters, digits and `._-+~`, anything else becomes `-`), then the release is made with `assets.links` to them (`link_type` package, `direct_asset_path` `/<file>`), so it is never public without them. Stop or a failure leaves the release unmade; files already sent stay in the registry. GitLab releases have no Attach files: they are public once made, so files are picked in New release. Checked against the stub (the tag goes to a local bare repository through `insteadOf`) and with `?gitlab` in the browser build; not yet on a real GitLab.
- Runs behind a tag (step 6): drafts and the newest release (at most 3) carry the newest 5 runs their tag started (GitHub `actions/runs?branch=<tag>`, GitLab `pipelines?ref=<tag>`; failures there just leave none). A dot on the release row shows the newest one's state, its tooltip lists them, a click opens it; a running one keeps the forge polling like other runs.
- Draft-then-tag (step 6): a GitHub draft of a tag that is only on this computer is saved first, with `target_commitish` the tag's commit, and the tag pushed right after, so a release workflow the push starts finds the draft. New release says so. If the push fails the draft stays and the error says so. Publishing and GitLab push the tag first as before.
- Publish question (step 6): lists the draft's files, and warns when the newest run of its tag is still running or failed, else when it has no files.
- Docs (step 7): `?release-files` starts the draft v0.4.0 with three files; the screenshot scenes `releases`, `attach-files` and `publish-release` take `docs/images/releases.png`, `attach-files.png` and `publish-release.png`; HOW-TO-USE has "Releases and their files"; README has a highlight and the mock switches. The confirm dialog now shows its lines before its warning, so a list follows the sentence that introduces it.
- Not done in M35: drag and drop of files (the window's drop overlay adds dropped folders as repositories, so the dialog needs its own handling first).

Cancelled 2026-12-19: drag and drop and the release workflow for Git Manager itself moved to M45, the check on a real GitLab to M39.

## Next: frontend rework v4 (started 2026-12-16)

From the research doc "Design libraries for Git Manager" (2026-12-15): keep our own look, put Reka UI (headless) under the few `ui/` parts whose hard part is behaviour, and style with Tailwind 4 on our own tokens. The aim is that an element's look can be read where the element is: today one element's CSS is spread over global variables, `style.css`, parents (surface remaps, `:deep`) and its own scoped block, which makes it hard to edit the UI together.

Rules (decided 2026-12-16):
- An element's look is the classes on that element, plus the theme, plus at most one surface. No new global rules, no `:deep`, no parent styling a child.
- Tailwind knows only our tokens (`@theme inline reference` in `src/style.css`): numbers are pixels on the golden-ratio scale (`p-13`, `gap-8`, `text-16`, `rounded-8`), named heights (`h-row`, `h-control`), named colours (`bg-bg-hover`, `text-muted`, `border-border`). Off-scale classes such as `p-4` or `text-lg` do not exist.
- Motion takes 111, 333, 666 or 1333 ms: `--dur-fast` (hover, press, folds, menus), `--dur` (dialogs, views, banners, progress), `--dur-slow`, `--dur-loop` (spinners); in classes `duration-111` and so on. `src/styleRules.test.ts` fails on any other.
- A class name a stylesheet styles is never also a Tailwind class (same test), so legacy names cannot pick up utilities by accident.
- The colour palette is the tokens' values; a new palette changes `:root` and the dark set only.

### M36: foundation: Tailwind on the tokens, Reka under dialogs and one select

1. Done: Tailwind 4.3.5 (`@tailwindcss/vite`), only its utilities (no reset), unlayered and last in `style.css`, so a class beats a global rule of the same specificity. Only `src/` is scanned.
2. Done: the theme mapped to the tokens; durations moved onto the four steps (menus and the press 111, dialogs and backdrop 333, spinners 1333).
3. Done: legacy class names that were also Tailwind classes renamed (`grow` → `wide`, `collapse` → `narrow`, `fixed` → `whole`, `filter` → `query`, `table` → `rows`, `inline` → `field`/`clock`, `text-wrap` → `row-text`).
4. Done: `DialogFrame` on Reka's Dialog, styled with classes only. Every dialog gains a focus trap, focus back to the opener, and the rest of the app hidden from screen readers; `autofocus` is honoured; Escape stays with `src/layers.ts`. `DialogHeader`'s title names the dialog.
5. Done: `ui/Select` on Reka's Select (list over the button, typeahead, `""` allowed as a value, Escape through the layer stack, not portaled so Settings' outside click and a dialog's focus trap count it as theirs). Used for Settings → Branches → Layout.
6. Measured: Tailwind adds 1.2 KB gzipped CSS; Reka (Dialog and Select) adds 34 KB gzipped JS (719 → 824 KB minified), most of it shared internals the next parts reuse.

7. Done: `ui/Button` (variants on classes, colours mixed at the element so surfaces still apply) and `cn()` (tailwind-merge told our scale) so a box's class wins over a ui/ element's own. The global `button` rules skip it through `:not(:where([data-button]))`, which leaves their specificity as it was. `IconButton`, `AddButton`, `StarButton`, `DismissButton`, `CancelButton` and the Select's button are on it; icon buttons moved to the scale (24 → 21 px, the add button 20 → 21). The lockfile is back to pnpm 8's format, which the dev setup uses. How to move a component: `docs/styling.md`.

8. Done: the tooltip, the context menu and its submenus placed by Floating UI; every select on `ui/Select` (`SelectOption` in the slot); the banners folder on classes. `src/styleProgress.test.ts` counts what is left (style blocks, `:deep`, `:slotted`, native buttons, global rules) and lets the counts only go down.

9. Done: the sidebar folder on classes, bottom-up (a class from a box loses to a child's own scoped rule, so the shared row parts in `ui/` went first: RowName, ItemCount, CountPill, UpstreamCount, StatusDot, AvatarImg, the tree row and its chevron, indent and folder). Single-use leaves merged into their parents (approved 2026-12-16): banners 10 → 5 files, sidebar 63 → 50. A sidebar row is the hover group `row`; the star and "..." show with `group-hover/row:`. `scripts/doc-screenshots.mjs` drives the new selects.

10. Done: the history folder on classes (34 → 20 files), checked by diffing every element's computed style before and after in two states (a commit with a preview, the work tree with search open). On the way: the column titles now leave room for the graph's scrollbar (they sat 15 px off), tree rows carry their own background transition (it came from the global `.files li`), and FileTree's box is on classes.

11. Done: the changes and diff folders on classes (diff 21 → 9 files, changes 15 → 9; a diff line is one component instead of five), checked the same way in three states (unstaged, staged, a commit's file). Long code lines in a diff now wrap instead of scrolling sideways; numbers, sign and staging box stay on a wrapped line's first row. cn() no longer drops a line height when a text size follows (our text sizes set no line height): Buttons given a text size had lost their inherited line height. Button carries its variant as `data-variant`, for the screenshot script.

12. Done: the dialog frame (`ui/dialog`), the shared dialog parts and the fifteen small dialogs on classes (35 files merged into their dialogs), checked against every dialog's computed style from before. Paragraph spacing in a dialog's body, header and warnings is a `:where` default on the box, so a paragraph's own class wins; DialogField, WarningNote, DialogHeader and DialogFooter take `cn()`. A dangerous confirm uses the danger Button (no primary shadow). 
13. Done: clone (19 → 7 files) and cleanup (11 → 4) on classes, checked against their computed styles from before, plus the open options, a picked repository and the result list. A cleanup list gives its rows their look as a `:where` default, like a dialog body's paragraphs.

14. Done: reshape (10 → 2 files), resplit (15 → 7) and review (26 → 14) on classes, checked against their computed styles from before (326 elements in the review sheet alone), plus a scrolled board and a picked line. Their headers no longer reach into the title (`:deep(h2)` set the margin it already had).

15. Done: schedule (8 → 2 files) and redate (5 → 2) on classes, checked the same way plus the drip-feed variant. The dialogs folder and `ui/dialog` are now free of `<style>` blocks, `:deep`, `:slotted` and native buttons: 167 components became 76 over the four dialog commits.

16. Done: settings on classes, 62 → 34 components. Single-use buttons, rows and lists went into their sections (the section nav into SettingsView, the branch-name and layout rows into BranchesSection and LayoutFields, the profile's parts into ProfileItem); CardTitle was SubTitle under another name. Checked against computed styles of nine states (every section, the profile and sign-in forms, a custom IDE, the full layout, the unsaved banner and both messages), light and dark. Two rules that never applied now do: `mono` inputs (pattern, testing, production, custom command) lost their font to the input's own `font: inherit`, and the host kind select's `min-width: 7rem` never reached the button inside ui/Select.

17. Done: queue on classes, 22 → 8 components. The view takes its header, scheduler note and three sections (SectionHead became a class list), the card takes the kind icon and the label every card started with, and the failed and scheduled cards their own buttons; CancelButton (two cards) and DueTime (its tick) stay. A card's state colour is a class from outside through cn. Matched the computed styles of four states (as is, a step running, a failed drip-feed step, empty) exactly, light and dark.

18. Done: files on classes, 8 → 6 components. FileRow takes the status letter and the Open button (a quiet icon Button, shown on the hovered and selected row through `group/row`). The outline on the selected row while the tree has keyboard focus moved from FileTree's `:deep(.tree-item.active)` onto the row itself (`group-focus-visible/tree:`). FileIcon, LineCounts and TreeCheckbox stay (used twice or more). Matched the computed styles of Changes and the commit detail exactly, light and dark; hover and keyboard focus checked with real input. The screenshot script's `li.row.file` had matched nothing since rows moved to TreeItem; it is `li.file` now.

19. Done: the Git log on classes, 3 → 2 components (GitLogHeader into GitLogView). Each command's line is a quiet Button laid out as a grid; a failure colours its status and command, the command a failure link points to is tinted and marked. Matched the computed styles of four states (as is, the failed command open and marked, all repositories, empty), light and dark; hover checked with real input. The mock gives its commands new times on every 3-second read, and an open row is keyed by its time, so a snapshot of an open row needs the reload paused.

20. Done: search, app, the last of ui, and App.vue on classes. Search 4 → 2 (ResultRow and ResultIcon into ResultGroup; the palette finds the highlighted result by `aria-selected`, not a class); Panes' grid and `col-span-2`; the drag label, the folder-drop overlay and Welcome; Dropdown and MatchText (`hit` kept as a name for the doc screenshots). Matched the computed styles of nine states exactly, light and dark (the drag label and folder-drop overlay switched on from the console). Every component outside the toolbar is now free of `<style>` blocks, `:deep`, `:slotted` and native buttons; what is left (19 style blocks, 6 `:deep`, 9 native buttons) is all in toolbar/.

21. Done: the toolbar on classes, 31 → 14 components. The seven plain buttons (Sync, Push, Publish, Undo, Reshape, Open in IDE, Settings) into Toolbar; the switcher buttons into their switchers, the repository menu into RepoSwitcher, Remove into RepoMenuItem; the picker's group, action, folder and tag rows and the gear into BranchPicker, › into PickerBranchRow. ToolbarButton is ui/Button (quiet, primary or pressed) with the toolbar's height; `segment` makes it one part of the Sync | Pull | Push pill and draws the hairline before it, so the pill no longer reaches into its buttons. Narrow labels hide with container variants (`@max-[80rem]/toolbar:`). The picker finds its highlighted row by `aria-selected`; rows show the star and › with `group-hover/row:` and `group-aria-selected/row:`. Matched the computed styles of nine states (wide, 1100 and 900 px, Settings open, fetching, the repository menu, the picker plain, moved and filtered) in light and dark. One change: ahead/behind and the upstream in a picker row sit at the right edge again (the rule meant to put them there had stopped matching). No component has a `<style>` block, `:deep` or a native button any more.

22. Done: the legacy rules in style.css are gone (47 → 0). Removed with no users left: the global button rules (no native `<button>` anywhere: checked in every view, the settings sections, a context menu and six dialogs), `.muted`, `.mono`, `.backdrop`, `.unsaved`, the `.files li` and `.branch` transitions and `:where(input[type=number])`. Moved onto their elements: `.badge` (cleanup dialog, diff bar, the account's "In use"), the graph row's transition, the toolbar menus' `animate-drop`, the views' `animate-fade-up`, and the tooltip (classes in tooltip.ts). What stays is a base with no element of its own: the page, the sidebar and toolbar colour remaps, the focus ring of form fields, keyframes, reduced motion, and the classes drag.ts sets. Matched the computed styles of the whole app in nine states, light and dark, and the tooltip.

23. Done: the last behaviour on Reka, and surfaces as `data-surface`. The context menu is Reka's DropdownMenu opened at the pointer (`reference`, `prioritizePosition` so a tall menu still fits): typeahead, submenus that stay open on the way to them, checked items as menuitemcheckbox. The variant chips stay ours (→ ← between label and chips, ↑ ↓ on to the next item); the row's tint follows the focus, which Reka also moves with the mouse. A menu opened from the keyboard starts on its first item, from the mouse on none; Escape puts the focus back. The toolbar's dropdowns are Reka's Popover (focus into the panel and back to the button; a click in a context menu opened from inside does not close them); the search palette is Reka's Dialog. `[data-surface="sidebar"]`, `"toolbar"` and `"page"` (the dropdown panels) replace the `.sidebar`, `.toolbar` and `.toolbar .menu` remaps. Matched, light and dark: every item, chip, separator and icon of three context menus (one opened in the window's corner) and the picker's options, the picker, the repository menu and the palette; and the whole app. Checked with real keys and mouse: typeahead, chips, the submenu on hover, the picker's › menu and its gear, Escape one layer at a time, outside clicks, a palette pick that opens a menu.

24. Done: palettes. Four new ones next to the classic colours, each in light and dark, picked under Settings › General with a small preview of each (it carries its own `data-palette`): Graphite (neutral greys, indigo), Paper (warm off-white, teal), Harbor (navy toolbar and sidebar in both modes) and Violet (lilac greys, the U2 line's colour). `src/palettes.css` sets the same tokens for light and dark; the setting is saved with the others (`palette` in settings.json, `classic` by default, unknown names refused) and mirrored in localStorage, so index.html sets `data-palette` before the first paint. The sidebar, toolbar and popups get their own `color-scheme`. Classic got three contrast fixes: muted text (it was 4.1:1 on a selected sidebar row), the light accent (4.3:1 on the sidebar) and dark text on the dark accent (white was 2.8:1). Pressed buttons mix a quarter of the text colour into the accent, as plain accent on the pressed tint was 4.3:1. Checked: every visible text against its real background in all ten palettes, with the history, changes, a context menu, the branch picker, the search palette and Settings open.

Merged (PR #15). The "next, one folder per pull request" list that stood here was done by steps 7 to 24.

Cancelled 2026-12-19: picking a default palette, and whether arbitrary values (`min-w-[16.25rem]`) are allowed for layout widths or get tokens, moved to M39.

### M37: feedback, bug and crash reports

Merged (PR #16), version 0.0.37.
- Feedback, bug reports and feature requests become issues on the app's GitHub repository, filed with one of the user's GitHub accounts or, without one, opened as a prefilled issue page in the browser. The whole report is shown before it goes out; the app has no server of its own.
- Crashes: a panic hook writes each crash to `<config dir>/crashes/`; at the next start the app offers to report it, while the `offerReports` setting is on.
- Secrets are redacted and the home folder becomes `~`; the log, which can name repositories and branches, is attached only when ticked.

### M38: setup checks, git outside PATH, clone fixes

Merged (PR #17, 2026-12-18).
- Git is found outside PATH, and a folder that cannot be added says why.
- Git and Git Credential Manager are checked at start and every six hours, along with the newest Git for Windows and Git Manager releases. Settings › Updates shows each with Install or Update (winget on Windows, Apple's installer on macOS); a dialog at start offers what is missing or newer, and the welcome screen offers Install Git.
- The whole toolbar, the account button and Settings work without a repository.
- Clone: a repository page link resolves to its clone URL; the folder can be picked or created, a bad path is marked, and controls that need an account hide without one.
- The sign-in window opens only for what the user clicked, and is not reopened after being closed.
- A failure in a dialog is hard to miss; the git command a dialog shows is labelled "Runs:".
- Lucide moved from the deprecated Vue package to the maintained one.

## Phase 8: trust, then deeper history work (proposed 2026-12-14, cancelled 2026-12-19)

Cancelled 2026-12-19: never approved; every milestone here moved into Phase 9 (see the roadmap table for where). M29 was done along the way by M36. The rules for history rewriting below still hold and are referred to from Phase 9.

Sorted from a brainstorm on 2026-12-13/14: a survey of 46 features in other git tools and related version control systems (Jujutsu, Sapling, GitButler, git-branchless, Graphite, Git Town, git-absorb, mergiraf, Magit and others), a shortlist of ten history features, and a wilder list. Only what fits the app's direction is kept; the names from the brainstorm are dropped. These are proposals: the order is open, and nothing here moves M22 to M27.

The direction behind it: history surgery that is far more powerful but still easy, because git is not a blockchain and its history can be rebuilt. The app already has most of the machinery (in-memory operations with `merge-tree` and temporary indexes, one `update-ref` transaction per operation, the evidence-based split blocks, conflict checks, the undo log, parent branches and the queue), so every milestone below reuses it rather than adding a second engine.

Rules for everything that rewrites history (proposed):
1. Plan first: show the resulting graph and the refs that will move before anything is written.
2. Proof before applying: the final tree is the same where that is promised, or the patch diff, or a test result.
3. One transaction, one undo step.
4. A model only proposes a grouping or a plan over pieces the app cut; it never writes code. The app carries the plan out and checks it.
5. Deleting hides with a record wherever possible, so nothing made by hand, committed or not, is lost by accident.
6. Pushed commits are refused by rewriting features unless explicitly overridden; local commits can be rewritten freely.
7. Stale plans, outdated diffs, moved refs and a changed work tree stop the operation cleanly.

### M28: tidy-up: shared mechanics, same components

Repeated mechanics are pulled into small helpers; components keep their names and stay small, since they are found with a component picker and edited by hand as well as with AI help. Deduplicate mechanics, not meaning.

1. Rust: helpers for running a git command, a ref transaction (`update-ref --stdin`), recording an undo step, and reading `log` and `for-each-ref` output, which are repeated across modules.
2. Async state: the hand-rolled `busy`, `loading`, `error` and stale-answer handling goes through `dialogTask()` or one small composable.
3. CSS: the ellipsis trio (about 31 files) and the panel background, border and radius (about 26 files) become shared classes or tokens.
4. Shared mechanics under the button wrappers (about 64 files), the field components repeated across dialogs and Settings, the review and resplit board columns and cards, and the queue and banner action rows. The named wrappers stay.

Rules: no change in behaviour; tests pass after each step; small commits that can be reviewed one by one; no new layer unless it removes repeats in several places; prefer deleting code to moving it somewhere cleverer. The result is reported as lines deleted.

### M29: sizing on the golden ratio

From a design canvas made on 2026-12-14 (History, Changes and a ratio sheet), liked but not built. Base size 13 px; type sizes 10, 13, 16, 21, 26 and 34 (steps of √φ) with a line height of 21; spacing on Fibonacci steps (3, 5, 8, 13, 21, 34, 55); heights 16 for pills, 21 for diff lines, 27 for rows, 34 for controls and 55 for the toolbar; radius 5 and 8. Sidebar, detail and graph split as 1 : φ : φ³ (210, 340 and 890 px at 1440); in Changes, files to diff 1 : φ, and the file list over the commit box φ : 1. After M28, so the sizes land in shared tokens once. Open: the sidebar at 210 px is narrower than today's 240 (fallback minimum 233); the sync buttons grouped; the font.

Done in M36: the tokens in `src/style.css` follow this (Fibonacci spacing, rows 27, controls 34, the panes 1 : φ : φ³ with a 233 px minimum sidebar, Geist), except the toolbar, which is 44 px rather than 55.

### M30: absorb fixes into earlier commits, patch diffs after rewrites

1. Absorb (git-absorb, Sapling): staged changes go into the earlier commits of the branch they belong to, instead of a "fix typo" commit on top. Each block goes to the latest commit it cannot be moved past, using the split evidence (a block edits lines a commit added, or uses a name it added). A plan lists every block with its target commit and the reason; blocks can be dragged to another commit or left staged. Applied in memory as one undo step. Blocks with no target stay staged with the reason. Stops at merge commits and at other authors' commits unless overridden. Checked by absorbing a fix into the middle of a five-commit branch: the final tree is the same as committing it on top, and one Undo restores branch and index.
2. Patch diffs (`git range-diff`): after reshape, resplit, regrouping or a pull that rebased, "What changed in the patches" pairs old and new commits and shows changed messages and hunks, without the noise of the move itself. Checked by rebasing a branch onto a new main with one real change: the patch diff shows exactly that change.
3. Recorded conflict resolutions (`git rerere`), turned on inside the app and shown: a commit whose conflict was resolved from a recording gets a badge with the date it was recorded, that resolution can be undone on its own, and old recordings can be listed and deleted. Could be split off if 1 and 2 are enough.

### M31: recovery timeline: snapshots of uncommitted work, operation log, lost commits

Today Undo covers the last ref-changing operation only and nothing uncommitted. This makes every change to the repository a point on a timeline.

1. Snapshots of uncommitted work (Magit's wip mode): the index and tracked work-tree changes are committed to hidden refs (`refs/git-manager/wip/...`) when idle, debounced, and before anything destructive (discard, hard reset, checkout over changes, branch delete). Untracked files only when turned on for the repository (open question).
2. Operation log (Jujutsu, GitButler): every operation records all refs, HEAD and the latest snapshot. Changes made outside the app are noticed from moved refs and logged as such.
3. Timeline: the graph as it was at any point, then restore everything or a single branch from then. Discard, hard reset and branch delete become recoverable.
4. Lost commits (from Not scheduled): commits, branches and stashes reachable only from the reflog or not at all, listed with their message and date and restorable.
5. Undo and Redo walk this log; the honest limits stay (nothing on the remote is touched).

Checked by discarding changes, closing and reopening the app, and restoring them; and by restoring a branch deleted two operations ago without touching anything else. Open: storage budget and pruning.

### M32: change IDs that survive rewrites, with a history per change

Hashes change on every amend, rebase and split; a change ID does not (Jujutsu, Sapling, Gerrit). Starts with a short design step.

1. The app gives each commit it makes an ID, stored in a commit trailer (or locally only, open question) plus a local table of every hash the change has had. Commits made elsewhere get a local ID when first seen.
2. Splitting gives the parts new IDs linked to the original; copying keeps or forks the ID by a rule shown in the dialog.
3. History per change: every version of a change, with the diff between versions; restore an older version, or a single file from it. Two diverged versions of one change are shown side by side instead of one silently winning.
4. Pull requests, undo and later plans refer to change IDs.

Checked by reshaping a commit three times: its ID, PR link and history follow it, and version 2 of just its test file can be restored. This is what first-class conflicts and stack sync would later build on.

### M33: regroup commits with a model, with proof that nothing changed

Pick a run of messy commits (such as fifteen "fix stuff" commits from an agent) and get a cleaner sequence with messages, with proof that the final tree is identical.

1. The changes are cut into pieces with stable IDs (the split blocks; added, deleted, renamed and binary files whole). The model gets the pieces and returns a grouping: a message and piece IDs per commit. It never writes code.
2. The plan is checked against the current diff and refused when stale; it is applied through a temporary index and one ref transaction. If anything fails, HEAD does not move.
3. The confirmation shows a proof badge (final tree identical) and the patch diff from M30.
4. Uses the model setting from M17 (local first); a provider of your own is an open question. Files excluded by an ignore file (like `.aiignore`) are never sent.

Checked by regrouping 15 commits into 4: the final tree is byte-identical and it is one undo step. The deterministic grouping from M18 stays the default.

### M34: stack sync and stack checks

Builds on parent branches (M16), background fetch (M24), worktrees (M22) and pull requests (M26).

1. After each fetch, every branch stack is trial-rebased in memory and marked "updates cleanly" or "would conflict with main in 2 files" (git-branchless).
2. Sync (Graphite, Git Town): pulls the default branch, finds branches that were merged (squash merges too, by patch ID) and offers to delete them, rebases the rest onto it, updates their PRs. Previewed, one transaction, `--force-with-lease` only. Clean updates can go out through the queue. Branch kinds decide who takes part: normal branches sync, parked ones are left alone, prototype ones sync but never push.
3. Check a stack: run the repository's test or build command on every commit in managed worktrees, in parallel where safe, cached per commit, command and a fingerprint of the lock files and toolchain versions (rerun when those change), without touching the work tree; mark each commit passed, failed or untested in the graph; a bisect mode names the first failing commit. A drip-feed refuses to push past a failing commit unless overridden.
4. Stacked pull requests: each child branch's PR targets the branch below. Whether to use GitHub's own stack support depends on what GitHub offers at the time; check before building.

Checked with three stacks after main moved: two update cleanly, the third is left alone with the reason; a stack with a broken middle commit is caught before pushing.

### Later ideas from the brainstorm (not scheduled)

Moved, with the research's later ideas, to "Later ideas" at the end of Phase 9.

- Conflicts as data (Jujutsu, GitButler): a rebase that conflicts still finishes, the conflict is stored in the commit and resolved later in any order, markers only appear on checkout, and pushing a conflicted commit is blocked. Paired with a structured, syntax-aware merge (mergiraf) inside the in-memory operations, with a review list of what it resolved. Needs M32. Resolution itself stays in the IDE.
- A query bar for commit sets (`mine() & ~empty()`, `author(lea) & touches(src/auth)`), highlighting matches in the graph live, acting on the whole set, and saving queries as smart folders in the sidebar. Search finds; this selects.
- A "my work" home view: my stacks with PR and CI state, trunk folded away, abandoned and rewritten commits shown as ghosts.
- Virtual lanes (GitButler): two branches applied to one work tree at once, changes assigned to a lane, each lane committing on its own. Invasive; late if at all.
- Removing a secret or a large file from all history, with a map from old to new hashes and a warning about clones and caches that still have it.
- Agents as first-class: a lane or worktree per agent, its commits watched and regrouped (M33) before a PR.
- Suggested cleanups prepared overnight by the queue and offered in the morning, never applied on their own.
- A repository health panel (commit-graph, maintenance, partial clone, sparse checkout, FSMonitor) with timings before and after; joins `git maintenance` under Not scheduled.
- Backing up local stacks and snapshots to hidden refs on a private remote, to pick up on another machine.

Left out of the plan: vanity hashes, made-up intermediate commits, merging two repositories' histories, branches that change rules by phase, issues and reviews stored in git, large-file location tracking. Blame stays out of scope (the IDE has it).

## Not scheduled

- Installer builds (`tauri build`) and first checks on macOS and Linux. (Moved to M45: a release workflow builds them.)
- Reads through gitoxide, if the M24 measurements show process start-up is the cost.
- Forgejo and Gitea as a third forge provider.
- `git maintenance` (Git Revenge suggests it past `gc.auto` 6,700 loose objects or 50 packs). (Moved to M44, repository health.)
- A trust prompt before opening a repo the app did not clone or create, listing hooks and risky config (Git Revenge).
- From Fork and GitKraken: co-author autocomplete in the commit box. (Redo moved to M41, lost commits to M48.)
- A licence, if the project is to be open source, and a packaged release build; both suggested 2026-12-14, not decided.

## Out of scope

- Side-by-side or word-level diffs, diff settings, blame. Use the IDE.
- Merge-conflict editing. On conflict the app pauses the operation, lists conflicted files with "Open in <IDE>", and offers Continue / Abort.
- Editing in diffs. The commit preview (M8) is read-only.
- File history, submodules beyond the clone option, LFS.
- Tabs, repository groups, workspaces, dashboards across repositories (decided 2026-12-11).
- Forge hosts other than GitHub and GitLab (Bitbucket, Azure DevOps). The git side works with any remote.

## Open questions

From the 2026-12-14 brainstorm (Phase 8):
- Order: settled 2026-12-19 by Phase 9 (shakedown and tidy-up first, models last).
- Licence: none yet; the README says the project is not open source for now.
- Change IDs: decided in M50. Local only; nothing is written into commits.
- Snapshots: decided in M48. Untracked files are opt-in per repository; the timeline is pruned with the Archive's days and has at most 1000 points.
- A full LLM (now M53 step 4): local first, a provider of your own (API key), or both behind one contract? Settled in part: classifiers, system one models and code completion models come before any full LLM.
- Golden ratio sizing: settled by M36 (233 px minimum, the ratio from about 1,600 px wide).
- Later ideas: is a structured merge tool (mergiraf) worth bundling or only detected; are virtual lanes worth the IDE seeing a tree that exists on no branch?

Earlier:
- None open. The app name stays "Git Manager" (decided 2026-12-09); the icon is a small transit map: three lines leave one station and split off to their own terminals, as resplit does with a branch.

## Phase 9: the open work, re-sorted (2026-12-19)

Everything still open from M6 to M38, and the cancelled Phase 8 proposals, in one order, plus the strongest ideas from the market analysis "State of the art in Git clients: a pre-scientific market analysis" (2026-12-15) and the Perplexity reports behind it (R1 to R14). Each item says where it came from. The order is a proposal; nothing here is approved yet.

How it is sorted:
- Trust first: check what is built on real repositories (M39), make the code easier to change (M40), close the gaps in undo (M41), and explain risky actions before they run (M42). The research's main finding points the same way: the recurring idea worth taking is a read-only explanation in front of a destructive action (rebase receipts, conflict prediction, a safe detached HEAD, bounded diffs).
- Then finish what earlier milestones left half done, one area per milestone (M43 to M46).
- Then make the commit engine's own analysis better in measured cycles (M47), before any model. The deeper history work (M48 to M51) builds on that.
- Models last, smallest first (M53). Decided 2026-12-19.

Already covered, so not repeated from the research: a command palette with the git command on hover (M20, M21), line staging (M2), stash with untracked files (M10), Clean up with Restore (M1), a background fetch you can turn off (M24), conflict checks before reshape, move, copy and revert (M23), reduced motion (M36).

Proposed for the Decisions list, from the research's anti-roadmap (R12): explicit consent, local-first defaults, reversible actions, visible state. No `Co-authored-by` trailer the user did not add (VS Code turned theirs on by default and took it back), no account needed for local work, no telemetry, nothing in the background that changes the repository, no simplification that removes information without replacing it.

### M39: shakedown and loose checks

The features have run ahead of real-world checks (the brainstorm said so on 2026-12-14, and it is still true). Nothing new is built here; what breaks is fixed.

1. The M6 testing sheet, in the desktop app, on card and the other repos in `WebstormProjects`: graph speed on card's full history, Open in IDE at a line, the GCM sign-in, pull requests and CI.
2. The checks earlier milestones left for the real app: the Commit button and review sheet on a real repository (M18); the pink and light green lanes on white (M21); a real GitLab account with merge requests, pipelines and release uploads (M25, M35); cloning a large public repository with each option and browsing a partial clone without downloads (M27, M24).
3. Pick the default palette after living with the five (M36), and decide whether arbitrary Tailwind values such as `min-w-[16.25rem]` are allowed for layout widths or get tokens. **Arbitrary values decided 2026-12-19:** a size on the scale is always its token class, and arbitrary values stay for one-off layout sizes, breakpoints, grid templates and `inherit` resets (`docs/styling.md`). Of 281 arbitrary values, 19 equalled a token; 16 became token classes, and three stayed because the token of that size means something else (a 14 px checkbox and a menu icon are not fold chevrons, a line-number column is not a toolbar button). `styleRules.test.ts` now refuses a spelled-out value that equals a numbered token (spacing, text size, radius). **Default palette decided 2026-12-23:** Classic stays.
4. `docs/features.md` brought up from M23 to now. **Done 2026-12-19:** up to M38.

Done when the sheet comes back all ✓, or each ✗ has a fix or its own item below. **Done 2026-12-23**: the sheet has been gone through; its answers per line are not recorded here.

Testing sheet (2026-12-19), for items 1 and 2. Run the desktop app (`pnpm tauri dev`, or the latest build), not the browser build. Answered in one line, as M6's was: `1✓ 2✓ 3✗ slow scroll 4– no GitLab …` (– for skipped).

| # | Where | Check |
|---|---|---|
| 1 | card, full history | Opens with the graph on screen in about a second; scrolling to the end loads pages without stutter; Sync, then a commit made in a terminal shows within a second (watcher). |
| 2 | Another repo in `WebstormProjects` (PawPassport, DocAlignerJS, …) | Switching to it and back is clean: sidebar, graph and detail belong to the repository shown. |
| 3 | Any repo, commit detail | A file opens in the chosen IDE at the double-clicked line. |
| 4 | Settings, Accounts | Add GitHub account: the GCM window opens once, and closing it does not reopen it (M38). |
| 5 | A GitHub repo with open PRs | Pull requests, checks, pipelines and releases load; clicking a PR selects its head; a running check turns green without Sync. |
| 6 | Any repo with uncommitted changes in several files | Commit writes one commit; "Commit as N commits…" opens the review sheet, Confirm writes them, one Undo takes it all back (M18). |
| 7 | History, light theme, Classic palette | Pink and light green lanes are visible on white (M21). Lanes 7 and 8 need a repo with 7+ lanes at once; card's merges may do. |
| 8 | GitLab (skip if no account) | Add account, open a project: merge requests, pipelines, a release with a file uploaded (M25, M35). |
| 9 | Clone a large public repo (e.g. git/git) with "last 50 commits" and "files when needed" | Clone, open, scroll the graph and open a commit preview: no download runs until Download is pressed (M27, M24). This clone offers Fetch more and Download. |
| 10 | A release draft on a test repo | New release with two files, Attach files on the draft, Delete file, Publish shows the file list (M35, already tried once on 2026-12-15). |
| 11 | Start the app with git renamed off PATH, or on a machine without it | The setup dialog names what is missing; Install Git works (M38). |
| 12 | Anything | What broke, lagged or felt awkward. Settings › About › "Send feedback or report a bug…" is a fair way to collect these. |

### M40: tidy-up

From M28. Its CSS and button parts were done by M36.

1. Rust helpers for what is repeated across modules: running a git command, one ref transaction (`update-ref --stdin`), recording an undo step, reading `log` and `for-each-ref` output. **Done 2026-12-19**, except the `log` and `for-each-ref` readers: git.rs already was the one runner; `rev`, `commit_of`, `branch_tip`, `is_ancestor`, `subject` and `git_dir` live there once; `undo::apply` is the one ref transaction and `undo::move_refs` applies and records, used by move, copy, merge, pull, spread dates, resplit, the commit plan and Undo itself; `test_git::sh` replaced five copies. The flaky call-count test now matches the whole path.
2. Async state (`busy`, `loading`, `error`, stale answers) through `dialogTask()` or one small composable. **Done 2026-12-19** for stale answers (`newest()`, 25 places) and for five dialogs' actions (`dialogTask().run`). Left by hand: `loading` flags, and actions whose catch does more than show the error (cleanup, merge, publish, create PR, release).
3. The frontend's `github` names become forge names (the `github` store, commands, components); left from M25 to stay clear of the branches that were open then. **Done 2026-12-19**: `useForgeStore`, `ForgeStatus`, `forge_status` and so on; `github_sign_in` became `forge_sign_in_again`. The saved `githubOnFocus` setting and the i18n keys keep their names.
4. The Decisions list says the toolbar is 55 px; it is 44 (`--h-bar`). Make them agree. **Done 2026-12-19.**
5. Added 2026-12-19: no string ends in an ellipsis. **Done**: 124 strings; `src/textRules.test.ts` keeps it that way.
6. Added 2026-12-19: action buttons start with their line icon. **Done**: app actions in the branch picker and search, the repository menu (its Add existing, New and Clone now on top), and 90 buttons across the app. Left without: tabs and choice rows, fold chevrons, menu variant chips, the tiny pills in branch rows, and text links.
7. Added 2026-12-19: long hints, explanations and messages as short as they can be. **Done**: 201 locale strings over 60 characters, 22% shorter; five backend errors.

8. Added 2026-12-19: three-step toolbar collapse (Open in IDE: full label, "Open", icon; the account: name and login, name, picture). **Done.**
9. Added 2026-12-19: zoom for the whole window (Ctrl+=, Ctrl+-, Ctrl+Shift+0, Settings › General), with the level shown for a moment after each change. **Done.**
10. Added 2026-12-19: one search field (`FilterInput`) for all seven search and filter fields. **Done.**
11. Added 2026-12-19: create buttons in sidebar headers. Pull requests +: Create pull request for the checked-out branch. Pipelines ▷: Run pipeline (a manual workflow on GitHub, the project pipeline on GitLab, on one of the remote's branches). Pipelines +: make one on the forge's web page, or as a starter file opened in the IDE. **Done.** The full builder is M54.

Result: the code steps (1 to 3) deleted 534 lines and added 454 (the new helpers and their tests included).

Same rules as M28: no change in behaviour, tests pass after each step, small commits, the result reported as lines deleted. Item 1 comes first because M41 changes every caller of `undo::record`.

### M41: undo that cannot miss

1. Write-ahead undo entries (the gap found in M23): in-memory operations (move, copy, resplit, redate, the commit plan) move refs first and write the undo entry after, so a crash in between leaves a change Undo does not know. The entry is written before the refs move, and the next load reconciles it by comparing each ref with its before and after. With M40's helper this is one place instead of 17. **Done 2026-12-19**: `undo::intend` writes the entry (pending) and its backup refs first, `Intent::done` settles it; a pending entry no running operation owns is settled on the next read (refs still at their old value leave it; with none left it goes). Used by `move_refs` and every operation that knows its new values in advance: create, rename and delete branch, reset, move commit, resplit, the commit plan, fast-forward pulls, updating a branch to its request, deleting a tag. Rebase, commits and annotated tags (git decides the result) still record afterwards; reshape has its own pending file.
2. Redo next to Undo (from Not scheduled). **Done**: an undone entry goes to `redo.json` with refs under `refs/git-manager/redo/` that keep its commits; Redo works while every ref is where Undo left it, and a new operation clears the list.
3. Detached HEAD that cannot lose work (research, complaint 2 of 10): a commit made on a detached HEAD gets a hidden ref (`refs/git-manager/detached/<sha>`) and a banner says so; switching away asks whether to make a branch first. GitHub Desktop has had an open request for this warning for years. **Done**: checked whenever the branches are read, so IDE commits count; not during a rebase or merge. Switching or checking out another commit asks Create branch, Switch anyway or Cancel (`dialogs.choose`).
4. Archive instead of delete (research, complaint 6): deleting a branch, here or in Clean up, keeps its tip under `refs/git-manager/archive/<name>`, listed and restorable, pruned after a set time. Today Restore works only right after deleting. **Done**: `refs/git-manager/archive/<kind>/<time>/<name>`, remote branches deleted in Clean up too; the sidebar's Archive section lists them with kept detached work and stashes; Settings › General keeps them 30 days by default (0 keeps them).
5. Stashes the same way (research, complaint 5): a dropped or popped stash is kept and listed, and "include untracked files" remembers its last value per repository, since `git stash` leaves untracked files behind by default. **Done.**

Checked by stopping the app between the ref update and the undo entry, and by restoring a branch deleted a week earlier (the clock set by hand). Done as tests: an `Intent` dropped before and after its refs move stands in for the stop, and an entry dated in the past for the week (`undo`, `detached` and `archive` tests). The real-app check is left for the M39 sheet.

### M42: previews before risky actions

The research's top cluster (R1, R2, R6). All read-only: nothing is written until confirmed, and each preview is shown only where it has something to say.

1. Rebase receipt: before reshape, Update from main and a pull that rebases, list the commits that will be rewritten, where they go and which refs move. Afterwards, "What changed in the patches" (`git range-diff`, from M30) pairs old and new commits and shows only real changes, without the noise of the move. Also after resplit and regrouping. Answers the most common complaint: rebases that seem to lose commits. **Done 2026-12-22**: the pull and Update dialogs list each commit with what happens to it (new commit, already there, merge left out), how many are on a remote already, the branches and tags that keep the old commits, and the commit the rebase would stop on (checked in memory, after the list shows); Reshape says the same for what it rewrites. The Pull menu's Rebase chip shows this first. Every rebase the app runs now sets `rebase.updateRefs=false`, as Reshape did, since Undo records one branch. Afterwards the notice and search everything offer "What changed in the patches", until the next operation; the undo entry remembers what to compare. `git range-diff` pairs commits by likeness, so a small commit that another was squashed into looked gone: what is not the same is paired by author, author date and subject first. Regrouping comes with M53, which does not exist yet.
2. Divergence story (complaint 4): when a branch and its upstream have diverged, show the local-only and remote-only commits side by side, and what Merge, Rebase and a lease-checked force push would each do. Today the app shows ↑2 ↓1 and leaves the story to the user. **Done 2026-12-22**: the pull and Update dialogs show both sides next to each other, with a mark on a change that both sides have and on merges a rebase leaves out. Pull also offers Force push, which says how many commits leave the remote and goes through the push receipt.
3. Push receipt (R6): before a push, the remote URL and the account, the commits that go out, a warning for a protected branch (from the forge, or the layout's protected branches), large or binary files, and a local secret scan of the outgoing diff with known token patterns (nothing is uploaded; a false positive is dismissed per line, since test fixtures trip these scanners often). A force push, wherever the app offers one, uses `--force-with-lease` with the value the app saw. A push URL that differs from the fetch URL, or a local-only branch going out, is named. Local checks are personal safeguards, not team policy, and the receipt says so. **Done 2026-12-22**: Push always shows it first (Enter confirms); Create pull request, Push later and Drip-feed show the same warnings about what they send. A dismissed line is remembered per repository, by a fingerprint of kind, path and value. A force push archives the commits it takes off the remote. The scan stops at a set number of commits and says when it did. Not covered: Publish, which sends every branch of a repository that has no remote yet.
4. Commit receipt (R6), shown only when something is off: author and email against the repository's profile, line-ending or whole-file whitespace churn, large or generated files, case-only renames, a commit on a protected branch. **Done 2026-12-22**: what was committed anyway is not asked again until the app closes, an author not again in that repository. On a protected branch it also offers a new branch. Not covered: the split sheet and Commit later.
5. Conflict radar (R1, after GitKraken and Fork): the M23 check also runs before Merge into main and Pull, and on request compares the current branch with other local and remote branches that touch the same files, labelled as a prediction (`git merge-tree`, no work tree touched). **Done 2026-12-22**: Merge had the check already; the Pull menu's Merge chip now asks first when files would conflict. "Predict conflicts with other branches" is in the checked-out branch's menu and search everything; it compares with at most the 60 newest branches.
6. Dry runs for destructive work-tree actions: Discard and any cleaning list exactly what goes (`git clean -n`), with untracked files called out. **Done 2026-12-22**: the app had no Discard, so it came with its preview: for one file (its menu in Changes) or everything (Changes, search everything). It discards through a stash that goes to the Archive, so the notice can bring everything back; repositories inside this one stay. Only the files that were listed go.

### M43: graph and sidebar leftovers

From M22, with the research's focus graph (Sapling's smartlog, GitLens's branch focus). The paged graph (M24) they waited for is in now.

1. Hide branches from the graph, with an "N hidden" note on top to show them again (Fork). **Done 2026-12-22**: per repository, together with the upstream of the same name; the checked-out branch cannot be hidden. The walk starts from the shown tips (`graph/scope.rs`), so hidden history is not read.
2. Only this branch: the checked-out branch, what it was made from and the default branch, the rest folded away. From smartlog: unpushed commits marked, and commits that landed or were rewritten shown as such. **Done**: `history/marks.rs` finds landed commits by patch (`--cherry-mark`), by author, date and subject, and as a squash.
3. Other worktrees with changes as dashed rows at their checked-out commit, with folder name and change count (GitVolt). **Done**, from the counts the sidebar has; a detached worktree whose commit is on no branch has no row.
4. Worktrees listed under their repository in the repository switcher. **Done**; the search finds them by folder and branch.
5. Remotes: Use as the main remote, Remove, and Copy URL for remotes without a forge. **Done**: the main remote is git's `checkout.defaultRemote`, not `remote.pushDefault`, which would move pushes.

Checked with tests on real repositories (`checks/graph_scope_tests.rs`) and in the mock UI. Not yet tried in the built app on a real repository.

### M44: big repositories and big diffs

1. Ask before a batch download in partial clones: a large commit preview and the commit engine's symbol reads say how many files are missing and fetch them in one go (from M24; today they fail as "not downloaded").
2. The watcher's fallback past 20,000 folders: watch `.git` only and refresh the work tree on focus (from M24; today it falls back only when the watcher cannot start).
3. Bounded diffs (complaint 3; one report calls GitHub's diff view near unusable past about 5,000 lines): a diff past a set size shows its first part and "Show N more lines"; a long file list loads in pages; large untracked files are not diffed until asked (Fork does this). Each step stays inside the 300 ms target.
4. Repository health (from Later ideas, Not scheduled and R14): size and shape (largest files and folders, number of refs and packs, as git-sizer reports), commit-graph and maintenance state, partial clone and sparse checkout, FSMonitor; `git maintenance` run and scheduled from there, with timings before and after.

Built 2026-12-22 on branch `M44`:

- Missing contents: `history/missing.rs` counts what a read would need and fetches it in one go. The commit preview shows a note with Download; the commit engine asks first (`viewmodels/downloads.ts`).
- The folder limit applies on Linux only, where each folder costs a watch; Windows and macOS watch the whole tree with one. On any system the watcher falls back to `.git` when the work tree cannot be watched, and the app then refreshes on focus.
- Diffs: the first 500 lines, then 1,000 more per click; a line longer than 2,000 characters is cut on screen; a new file over 1 MiB waits for "Show it"; file lists load 200 rows at a time. Ticking a hunk that is shown in part stages all of it.
- Measured in the demo build on a busy machine: 124 to 271 ms per "Show more", 259 to 294 ms for the next file (once 596 ms, coming from a diff with 3,500 lines shown), about 60 ms per page of files. Not measured in the desktop app.
- Repository health: in search and in the sidebar's "..." menu. Maintenance runs `loose-objects`, `incremental-repack`, `pack-refs` and `commit-graph`, not `gc`: Undo and the Archive may still need commits that nothing points to. Turning the schedule on was not tried, because it changes the system's task scheduler and the global git configuration.

### M45: forge and release leftovers

1. One GraphQL query for open pull requests with `statusCheckRollup`, in place of a check-runs call per PR (M25, M26). **Done 2026-12-22**: `github::overview` asks for the default branch, the open requests and their checks at once; when GitHub does not answer it, the calls per request are used as before.
2. Publish to GitLab, and GitLab authors' pictures in the graph (M25). **Done 2026-12-22**: the Publish dialog offers the accounts of every host, with a GitLab account's groups as owners. Authors come from GitLab's GraphQL, 10 commits per query, because it refuses larger ones.
3. Edit release notes after saving (M26). **Done 2026-12-22**: "Edit title and notes" in every release's menu, drafts and published ones, read from the forge when the dialog opens.
4. Drop files onto the release dialogs: the window's folder-drop overlay leaves files to an open dialog (M35). **Done 2026-12-22**: files go to the dialog on top when it takes them (New release, Attach files); under any other dialog a drop does nothing.
5. A release workflow for Git Manager itself (tauri-action: Windows, macOS and Linux, uploading into the draft for the tag). It is the first real test of M35's draft-then-tag order, and builds the installers from Not scheduled. Settings › Updates (M38) already looks for these releases. **Written 2026-12-22, not run yet**: `.github/workflows/release.yml`, see [docs/development.md](docs/development.md#releases). It first runs when a version tag is pushed.
6. Reviewers suggested from CODEOWNERS in Create pull request (R4). **Done 2026-12-22**: GitHub's and GitLab's files, with how many of the changed files each person or team owns. Nobody is ticked at first, because asking notifies them.

Checked with tests against stub servers and in the mock UI; the GitHub query against GitHub's published schema, the GitLab author query on a public project. Not yet tried: a signed-in GitLab account, files dropped on the built app, and the workflow, including first builds on macOS and Linux.

### M46: commit engine leftovers

From M18.

1. "Commit later" queues the reviewed plan, not only what is staged with the typed message. **Done 2026-12-22**: Later on the review sheet queues its commits, branches, merges back and staggered dates; Later under the commit box queues the one commit Commit would make. The commits are written when they are queued and placed when they are due, and an item is refused when a branch moved, or when files whose changes would leave the work tree were edited meanwhile. Items queued before still run. Undo knows a queued commit now; before, it did not.
2. The resplit board writes through the executor (`execute.rs`) instead of `resplit::create`, so there is one writer and one undo path. **Done 2026-12-22**: `resplit.rs` only loads and checks the board; `execute::land` moves the refs for Confirm, queued plans and the board. One change: when the checked-out target of "merge into" cannot move, nothing is created, where the branches used to stay.

Found on the way and fixed: when a plan sent every change to two or more other branches, Undo deleted the branches and did not bring the changes back to the files; and queued commits had the icon of a push. Not covered: the commit check (M42) does not run for Later, as before. Not tried in the desktop app with the system's scheduler.

### M47: the analysis cycle: static and dynamic

Decided 2026-12-19: before any model, the commit engine's own analysis gets better in measured cycles. A model can only be judged against a baseline, and better evidence is expected to give more than a model on top of weak evidence.

1. An evaluation set from real histories: this repository, card, other repositories in `WebstormProjects`, a few public ones. Runs of real commits are squashed back into uncommitted changes, the engine splits them again, and the result is scored against how they were actually committed (blocks kept together or apart, order, branch). `scripts/split-eval` prints the score per rule, as `scripts/bench` does for speed.
2. The cycle: measure, change one rule, measure again; keep the change if the score goes up and no fixture test breaks. Every wrong split found becomes a fixture test. The scores are written into this plan after each cycle.
3. Static analysis: references resolved by scope (stack graphs, or tree-sitter `locals.scm`) instead of matching names; imports resolved to the files they load; renames followed across files.
   - Done 2026-12-19 on `lea/lea`: no rules per grammar any more. `symbols.rs` reads each file at the best level of detail it has, like levels of detail in a game: a syntax tree with the grammar's tags query (`tags.scm`, as GitHub's code navigation uses), a syntax tree alone (declarations by their `name` field, data by `key` and `value`, else top-level statements as blocks), Pygments' tokens, or nothing. Libraries: tree-sitter-language-pack (MIT; 426 languages, 78 with tags queries; grammars for TypeScript, JavaScript, Rust, Python, CSS and JSON stay built in, the others are downloaded on first use in the background, checked against SHA-256 sums built into the crate) and rubricator (MIT/Apache, Pygments' BSD-2 lexers: all 600 of Pygments' lexers compiled to Rust, about 9 MB). Comment lines and line names in `units.rs` come from the lexer too. Language facts that are not grammar (Rust items private unless `pub`, ES modules share what they export, Go shares capitalised names) stay in one small function. Lost against the old rules: trait-impl methods in Rust and `impl` blocks no longer count as public; CSS rules are named `rule` (were `selector`).
   - Prototype 2026-12-20 on `main`: changes below the level of whole definitions, as facts (`facts.rs`): calls a definition gains, loses or changes (with the new condition a call sits under), branches gained or lost, values changed in place, settings and elements added to data, style and template blocks. Descriptive only, never why: the facts are data so a model can word them later (M53). Read from Pygments' tokens, so every language with a lexer gets them; descriptions now read `take_damage calls queue_free() if health <= 0`, `version 1.0.0 → 1.1.0`. No library: syndiff (the only tree-sitter tree differ on crates.io) needs tree-sitter 0.26 and is barely used. Also the lexer level now finds methods behind a receiver (`func (s *Server) handle(`). Not yet: return values, parameters, the summary line, and the plan's messages (`commit_plan/messages.rs`).
   - **Done 2026-12-21** on `rework/backend`: one writer for commit messages (`services/changes/engine/messages.rs`) with these facts, behind Suggest, Commit with an empty summary and the split sheet; `suggest.rs` is gone, its diff reading is `reading.rs`.
4. History: files that changed together before, as a weak link (open since M15), read once per repository and cached, bounded so big repositories stay fast.
5. Dynamic analysis: run the repository's test or build command on a commit in a managed worktree, without touching the work tree. That runner is reused by M51. Coverage, where the project produces it, links a test to the code it runs, as a strong link between test and code blocks.
6. The same evidence serves absorb (M49), and is what the models in M53 would later be given.

**Built 2026-12-22 on branch `M47`.** What each step came to:

1. **Done.** `scripts/split-eval` (`checks/split_eval.rs`, `engine/trial.rs`) takes runs of 2 to 4 real commits in a row, squashes each, splits it again and compares. The fixed set is pinned to commits: this repository, card, PawPassport, prideflag, animalcert-dev, and ripgrep, click, pinia and fzf. A run takes about 50 seconds and only reads. The score is B-cubed F1 over the blocks (kept together and kept apart weigh the same), averaged over the repositories, where one with fewer than 20 runs counts less. Every other run is held back, to see whether a rule only fits the runs it was made on. Per rule it prints how many links it made, how many joined blocks of one real commit, and what the score loses without the rule; `--wrong <rule>` lists its wrong links. Order and branch are printed next to the score, not in it: real commits that do not depend on each other have no order to find, so order comes out near chance.
2. **Done**, scores below. Each kept rule has a fixture test.
3. **Done**, except return values and parameters as facts, see below. Names bound inside a function, by the grammar's `locals.scm`, no longer link to definitions elsewhere. Imports in JavaScript, TypeScript, Vue, Python and Rust are resolved to the files they load, through files that pass names on (`services/changes/imports.rs`). A renamed file goes with the imports that follow it.
4. **Done.** `engine/together.rs` reads the last 1,000 commits once per repository, then only new ones. Commits with more than 30 files do not count. A file that changed with another in at least half of its commits, three times or more, is a weak link: it places a block nothing else places, and never joins two commits.
5. **Done.** `services/runs/` checks a commit out in one managed worktree per repository, in the app's cache folder, runs the command there and passes its output on; it can be stopped. In the commit menu: "Run a command here". With `{test}` in the command it runs once per test file, and an LCOV file it writes is kept as the definitions that test runs. The split links a changed test to the changed code it runs when no name links it to any, and when that is at most three blocks.
6. **Ready.** Links are made in `evidence::edges` and `together::weak` from the blocks alone, not from the split, so absorb (M49) and the models (M53) can ask for them. M51 can call `runs::run`; it runs one command per repository at a time, so running a stack in parallel needs more than one folder.

| Engine | Score | First half | Held back |
|---|---|---|---|
| Everything in one commit | 68.2 | | |
| One commit per file | 65.9 | | |
| One commit per folder | 71.2 | | |
| Before M47 | 66.8 | 66.8 | 66.8 |
| + removed and new uses, styles with their markup, nearest change in the file | 69.1 | 68.5 | 69.5 |
| + a commit that uses exactly one other joins it; history; tests by the name of their file | 71.4 | | |
| + scopes and imports | 71.5 | | |
| + keys with the code that reads them, paths of renamed files | **71.6** | 71.2 | 72.0 |

Per rule: how many of its links join blocks of one real commit, and what the score loses without it, before M47 and now.

| Rule | Right before | Worth before | Right now | Worth now |
|---|---|---|---|---|
| Helpers with everything that uses them | | 4.1 | | 6.5 |
| Same file | | 4.3 | | 2.9 |
| Names one block adds | 97.4 % | 2.5 | 97.3 % | 2.0 |
| History | | | | 1.6 |
| Formatting, comments and docs each together | 71.8 % | 1.7 | 71.8 % | 1.4 |
| New uses of a changed definition | | | 92.9 % | 0.9 |
| Nearest change in the file | | | | 0.8 |
| A commit that uses exactly one other joins it | | 0.1 | | 0.5 |
| Tests | 61.7 % | 0.7 | 61.7 % | 0.4 |
| Moved lines | 81.5 % | 0.2 | 81.7 % | 0.4 |
| Call sites of a changed signature | 95.7 % | 0.2 | 96.4 % | 0.3 |
| Removed definitions with their uses | | | 97.5 % | 0.3 |
| The only change in a folder | | 1.4 | | 0.3 |
| Tests by the name of their file | | | | 0.3 |
| Styles with their markup | | | 93.9 % | 0.2 |
| Keys with the code that reads them | | | 91.3 % | 0.2 |
| The same rename | | 0.1 | 98.1 % | 0.1 |
| Lock files | 55.7 % | 0.4 | 55.7 % | -0.1 |
| Import lines | 98.7 % | -0.4 | 98.7 % | -0.2 |

Import lines and lock files stay although they cost a little: without them a commit would not build on its own.

Tried and dropped: tests linking only by a new use (62 to 81 % of its links right, score 0.05 lower); moves that ignore lines found in more than two blocks (81 to 88 % right, 0.04 lower); a looser limit for history (same score, held-back half 0.6 lower).

How to read it: 71.6 is only just above one commit per folder, and a real history is not the one right split. Most links counted as wrong are real dependencies between two commits somebody made separately.

Left, with the reason:
- Return values and parameters as facts of their own (from the prototype note in step 3): they change what messages say, not how changes are split, and this evaluation cannot score messages.
- Coverage has no score: the evaluation would have to install and test every past commit. It has fixture tests only. Neither do renamed files: the sampled runs hold about three, none with a changed import.
- Docs and comments stay in commits of their own (decided in M15). Joining them with the code would raise the score; that is a decision, not a measurement.
- "Run a command here" was checked with tests on real repositories and in the mock UI, not in the built app.
- Closing the app while a command runs leaves the command running until it ends by itself; Stop ends it with everything it started.

### M48: recovery timeline

From M31, unchanged in substance.

1. Snapshots of uncommitted work (the index and tracked changes) to hidden refs when idle and before anything destructive; untracked files opt-in per repository.
2. An operation log of all refs, HEAD and the latest snapshot per operation; changes made outside the app noticed from moved refs.
3. Timeline: the graph as it was at any point; restore everything or one branch from then.
4. One list of what can come back: lost commits, dropped stashes and archived branches (M41), with message and date (`git fsck` for what nothing points to any more).
5. Undo and Redo walk this log. Nothing on the remote is touched, as before.

Built 2026-12-22 on branch `M48` (`services/undo/timeline/`, `services/undo/lost.rs`, the Timeline dialog):

- A point is made before and after every operation that changes branches, HEAD or files, when refs moved outside the app (named by the newest reflog entry), and when uncommitted work has been left alone for 10 seconds, at most once a minute. Snapshots are made in a private index: the files, the real index and the stash list stay as they are.
- The log is `timeline.json` in the git folder, one per worktree, with only what moved per point. One ref per point under `refs/git-manager/timeline/` keeps its commits from git's gc. (`refs/worktree/` was tried: `git gc` in the main folder deletes what only a linked worktree's ref keeps.)
- Restore everything: local branches, tags, HEAD, the index and tracked files. Remote-tracking branches and the stash list stay. A branch that another worktree has checked out stays and is named; untracked files are never overwritten or deleted. One branch, or only the uncommitted work, can come back alone.
- What can come back: the Archive, and commits and stashes found through the reflogs, the undo log, the timeline and then `git fsck`. Older versions of commits still on a branch (after a rebase or an amend) are hidden until asked for.
- Undo and Redo: every step is a point. Undo now also takes back a discard and a "Restore everything". Redo does not offer a discard again. The undo log holds 100 operations (20 before).
- Right-click on Undo or Redo in the toolbar: Undo, Redo, Open timeline.
- Removing a worktree with uncommitted changes keeps them in the Archive as a stash.
- Storage: points go after the days the Archive keeps things (Settings, General), at most 1000 stay, snapshots older than a day are thinned to one an hour, and files over 50 MB are left out and named. There is no limit in bytes.
- Cost: 4 git calls before an operation and 6 after it in a clean work tree, some of them at the same time; more with uncommitted changes. Not measured on a large repository.

### M49: history surgery

From M30, under the Phase 8 rules for rewriting.

1. Absorb (git-absorb, Sapling): staged changes go into the earlier commits they belong to, using M47's evidence. A plan lists each block with its target and the reason; blocks can be dragged elsewhere or left staged; one undo step. Stops at merges and at other authors' commits unless overridden.
2. Recorded conflict resolutions (`git rerere`) turned on inside the app and shown (complaint 10): a badge on a step resolved from a recording, with its date; each resolution can be undone on its own; old recordings can be listed and deleted.

Patch diffs, the third part of M30, moved to M42.

Built 2026-12-23 (`services/changes/engine/absorb.rs`, `services/rewrite/recordings.rs`, the Absorb and Recorded conflict resolutions dialogs):

- Where a block goes: from the newest commit down, to the latest one it cannot be moved past, because it wrote the lines the block changes or touches, or because the block needs it (`evidence::edges`). A block nothing holds goes where a commit or another block needs it, where the same definition was changed, or where a weak link (`together::weak`) points. Imports and added helpers go along with the change that uses them. The rest stays staged. Every block says why.
- The walk covers the commits only this branch has, at most 50 along first parents. It stops at the first pushed commit, merge or commit by another author (an email other than `user.email`); each has its own checkbox. A merge itself never takes changes. A few commits behind the stop are still read, to say where a block belongs.
- Applying: the branch is written up again in memory and must end with the same files as a commit on top, else nothing moves. It lands through `execute::land`, and the index and files are not touched. Undo and Redo move the branch alone (`reset --soft`), so what was staged is staged again.
- Only whole blocks can be moved in the dialog, not single lines. Lines that a formatter moved are not followed.
- Recordings: every git command of the app runs with `rerere.enabled=true` and `rerere.autoUpdate=false`; no config is written. A file resolved from a recording stays in conflict until it is ticked. Git then has an `rr-cache` folder in the repository, which makes git in a terminal use the recordings there too, unless the user's config says no.
- Git does not say which files it resolved from a recording, nor which file a recording is about. The first is worked out by making the step's conflict again in memory and comparing it; the second is noted in `git-manager/recordings.json` in the git folder. Recordings made in a terminal show as "Unknown file".
- Undo on a file brings its conflict back and deletes that recording. The badge is there while the step is in progress; once Continue has gone past it, only Undo of the whole operation takes it back.
- Tested on throwaway repositories (`checks/surgery_tests.rs`) and, with made-up answers, in the browser in light and dark. Not tried: the desktop app itself, a real project's history, and how long a plan takes on a large repository.

### M50: change IDs

From M32, unchanged: an ID per change that survives amend, rebase and split (Jujutsu, Sapling, GitButler's change-id header); a history per change with the diff between versions; two diverged versions of one change shown side by side.

Design (2026-12-23):

- **Where the ID lives.** Local only, in `app.db`: `cache.db` may be deleted at any time, and what a change was called before a rewrite cannot be asked of git again. Nothing is written into commits. The table has one row per hash a change has had, keyed by the shared git dir, so a repository's worktrees share it.
- **When a commit gets one.** At once, without a row: the ID of a commit that was never rewritten is worked out from its hash, in the letters `k` to `z` as Jujutsu does, so it never looks like a hash. It is the same in every clone. Rows are written only when a commit is rewritten. So a repository with a million commits costs nothing, and the graph never reads the table.
- **Amend, reword, rebase, move, redate, absorb.** The new hash is the next version of the same change.
- **Copy.** A copy is a change of its own, linked to the original. A box in the copy dialog keeps the ID instead, for a fix that goes to several branches and should stay one change.
- **Split.** Every part gets an ID of its own, linked to the original.
- **Squash.** The result is the next version of the commit the others went into; those are linked to it.
- **Undo and Redo.** They bring back a hash that is in the table, so the change is at that version again. No version is added.
- **Rewrites made outside the app.** The timeline (M48) is the one place that sees every ref that moved, by whichever program, so the IDs are followed there and not in each operation. The branch's reflog gives the steps in between. Old and new commits are paired by author, author date and subject, then by patch, then by `git range-diff`; what is left is a split or a squash when the files say so, and otherwise a new change. An operation that knows better says which commit came from which.
- **How long.** The IDs stay. The old commits stay as long as the timeline keeps them from git's gc; a version whose commit is gone is listed as such.

Decided 2026-12-23: local only. Nothing is written into commits, neither a trailer in the message nor a header as Jujutsu and GitButler write. Either would take the ID to other clones, but changes messages or hashes and ends up on the remote.

Built 2026-12-23 on branch `claude/m50-282548` (`services/history/versions/`, `services/rewrite/restore_version.rs`, `app/002_changes.sql`, the change history dialog):

- The commit details show the change ID and which version the commit is. A click, or "Versions of this change" in the commit menu, opens the history: every version with what made it, when, what it changed and the branches that have it; the difference since the version before, the difference to the change now, and its own patch.
- Restore a version, or one file of it. It becomes the next version of the change, and the later commits of the branch are put on top again. Everything is worked out in memory first: a conflict, a merge commit after it, a branch checked out in another worktree, or a change already on the remote's default branch refuses and changes nothing. Commits that a remote has are only rewritten after a warning. One undo step.
- Two versions of a change on branches, where neither came from the other: a mark on the graph row, and both patches side by side in the history, with "Use this one".
- Copying: a box in the copy dialog, off at first, keeps the change ID; the text next to it says what each choice means. Dropping a commit on a branch always makes a change of its own.
- Pull requests: the history shows the requests of every branch that has any version of the change, so a rewritten commit still leads to its request before the push. Each version is named by the operation that made it, in Undo's words.
- IDs are followed in `timeline::record` only, so a new operation is followed without a call of its own.
- Limits: a rewrite that also changes the message, the files and the author date at once is a new change. A cherry-pick made outside the app is not linked to its original. A request that was squashed on the forge is not followed into the squash commit. What was rewritten before the app first saw the repository has no history. The IDs are not in the Archive or the timeline dialogs, and undo does not take a change ID to undo.
- Not tried in the desktop app: only fixture tests on throwaway repositories, and the UI in a browser with demo answers. Not measured on a large repository; the graph itself reads nothing new, but the check for diverged changes runs after each graph load.

### M51: stacks

From M34, plus bisect from the research.

1. After each fetch every branch stack is trial-rebased in memory: "updates cleanly" or "would conflict with main in 2 files".
2. Sync: pull the default branch, find merged branches (squash merges too, by patch ID) and offer to archive them (M41), rebase the rest, update their pull requests. Previewed with M42's receipt, one transaction, `--force-with-lease` only.
3. Check a stack: the M47 runner on every commit, cached per commit, command and a fingerprint of lock files and toolchain versions; passed, failed or untested in the graph. A drip-feed refuses to push past a failing commit unless overridden.
4. Guided bisect (complaint 9): pick a good and a bad commit; the runner or the user marks each step; the first failing commit is named and selected. SmartGit has a guided version; git has the algorithm.
5. Stacked pull requests, each child's targeting the branch below; check first what GitHub offers by then.

What the forges offer (read in their official docs on 2026-12-23):

- **GitHub** has stacked pull requests of its own ([concept](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests), [REST](https://docs.github.com/en/rest/pulls/stacks)). A stack is an object with ordered requests, bottom to top, all in one repository; each request's base must be the head of the one below. Matching bases alone make no stack: it is made with `POST /repos/{owner}/{repo}/stacks` (`pull_requests: [1, 2]`), extended on top with `POST .../stacks/{number}/add`, found with `GET .../stacks?pull_request=N`, and taken apart with `POST .../unstack`. Rules and checks count against the stack's base, and after a merge GitHub rebases the next request onto that base. The old merge endpoint refuses stacked requests; `merge-async` replaces it (this app merges no requests). The docs do not say: which plans and GitHub Enterprise versions have it, a size limit, and what changing the base of a request in a stack does.
- **GitLab** (19.1 and later, all tiers) finds stacks by itself: a merge request that targets another open one's source branch, by the same author, up to 20 of them ([docs](https://docs.gitlab.com/user/project/merge_requests/reviews/stacked_merge_requests/)). There is no API for a stack. When a request is merged and its source branch deleted, the next one gets the default branch as its target.
- **So**: the app opens each request against the branch below, which is all GitLab needs and works on any GitHub version, and on GitHub then links them as a stack. When the link is refused (an older server, a stack that branches out), the requests stay as they are and the message says so. Bases are changed only where they are wrong.

**Built 2026-12-23** (`services/stacks/`, `services/runs/{checks,bisect}.rs`, dialogs `syncStack`, `checkStack`, `bisect`, `stackRequests`):

- **Trial rebase** (`trial.rs`): one `git merge-tree --stdin` replays the next commit of every branch, so the number of git calls follows the longest stack. It runs whenever the branches changed, so after each fetch that brought something, and only for stacks that moved. Measured on generated repositories of 2,000 files with stacks of three branches, two commits each, a third of them conflicting: 30 branches 1.7 s, 270 branches 3.8 s, both 24 git calls; with nothing new 0.4 s and 1.0 s, 7 calls. The computer was busy with other builds then: git needed about 0.1 s to start, and the same trial took 12 s at a worse moment. A test holds the number of calls. The 300 branches with the newest commits are tried. The trial's trees stay as loose objects until git's own clean-up.
- **Landed** is decided by patch id (whole branch or single commits) or by author, date and subject for amended commits. The trial compares patches as text for all branches at once and can be wrong about binary files; the sync asks git per branch.
- **Sync** moves what it can: a branch that conflicts stays with everything on top of it. So do branches checked out in another worktree, and branches whose remote one has commits the local one never had. The basis of the preview is checked again before anything moves.
- **Checks** are kept in `cache.db` per commit, command and fingerprint. Up to four at a time, each in a folder of its own next to the M47 one. A command that cannot be found is an error, not a failed commit. Exit code 125 skips, as in `git bisect run`.
- **Drip-feed**: a failing commit is refused when queueing and again when the push is due.
- **Bisect** uses `git rev-list --bisect-vars`, so git picks the commits and nothing is checked out in the work tree; the marks live as long as the app is open.

Checked with fixture tests on throwaway repositories, a local bare remote and stub forge servers, and in the browser build with demo answers in light and dark.

Not tried: the desktop app; a real GitHub or GitLab, so also whether GitHub accepts the link and a changed base in a real stack; the trial on a large real repository; macOS and Linux.

### M52: accessibility

Extended 2026-12-25: Settings has its own Accessibility section: text size in percent with Reset, high contrast, colours for red, green and blue blindness, for no colours at all and one universal set, shapes in the graph as a switch of their own, and sounds.

Also 2026-12-25: what is not picked there follows the system. Every settings page has the same titled groups and rows, with Appearance and Help and logs as pages of their own. Errors say in one line what is wrong and what to do; a failed action is taken back. Every diff goes through `components/diff/CodeLines.vue` or DiffView, with the same colours, sticky line numbers, syntax colours and marked words.

From R8.

1. A colour-blind-safe lane palette (based on Okabe–Ito) as a choice next to the metro colours, and something besides colour on each lane, such as a marker shape or the branch name where a lane starts.
2. A keyboard graph cursor: ↑ ↓ between commits, ← → between lanes. ← → fold merges today, so the two need one rule.
3. Text size and density settings.
4. Screen-reader labels on graph rows: commit, branch labels, state.

Checked with a synthetic repository of 24 lanes, as the analysis suggests, and with a screen reader.

Built 2026-12-24, all in Settings › General: **Graph lanes** (Metro, or colour-blind safe: colours measured to stay apart with red, green and blue blindness, and one of five shapes per lane), **Text size** (text only; zoom stays for everything) and **Rows** (compact, normal, comfortable). In the graph ← → still fold and unfold merges, and Shift+← → go to the lane next to it. The graph is a list to a screen reader, with one label per commit. Tests cover the colours, the 24 lanes and the labels. Still to do: hearing it with a real screen reader (VoiceOver, and NVDA or Narrator on Windows).

### M53: models, smallest first

Waits for M47. Decided 2026-12-19: models come in this order, and each step must beat the M47 baseline on the evaluation set before the next one starts.

1. Classifiers: small trained models on features the analysis already computes, such as the kind of a change, whether two blocks belong together, or which commit a fix belongs to. They break ties and order commits; strong evidence still decides. Trained and tested on the M47 set; small enough to ship with the app; CPU only.
2. System one models: fast models with no reasoning step, such as embeddings: similar commits and blocks, search ranking, grouping by meaning where names do not link. Milliseconds per call.
3. Code completion models: a small fill-in-the-middle code model completes the commit summary, the description and branch names as you type, as ghost text accepted with Tab.
4. A full LLM last: rewriting messages (was M17), regrouping a run of commits with proof that the final tree did not change (was M33), explaining a conflict in plain words. Local first; a provider of your own is an open question.

Rules for all four: off by default; downloaded once on first use and then offline; a model only proposes, and the app checks and applies (Phase 8 rule 4, GitKraken's `gk ai compose` and `apply-plan` work the same way); a model never writes code; no `Co-authored-by` trailer; files matched by an ignore file (`.aiignore`) never reach a model.

### M54: pipeline builder

Added 2026-12-19. Today the Pipelines + opens the forge's own editor or makes a starter file, and ▷ runs a workflow on a branch (M40). This builds pipelines in the app, as nodes.

1. A canvas: triggers (push, pull request, schedule, by hand with inputs), jobs and their steps (an action or a script). Edges are `needs:` between jobs; GitLab's stages are columns.
2. It reads and writes the real file, GitHub workflow YAML or `.gitlab-ci.yml`, keeping comments and key order (a YAML library that keeps them, not our own parser). What the canvas cannot show stays as a raw YAML node, never dropped.
3. A side panel per node: runner, matrix, environment, secrets by name only (never their values), cache and artifacts.
4. Checks while editing: unknown keys, cycles in `needs`, a job that can never run; GitLab's CI lint API, and actionlint for GitHub where it is installed.
5. Templates for build, test and release, for the languages M47's analysis finds in the repository.
6. Saved as an ordinary file change and committed like any other; ▷ Run pipeline starts it once pushed.

Open: a canvas library (Vue Flow, say) rather than our own; how much of GitLab's `include:` and `extends:` to show.

### M55: the missing browser logins

Added 2026-12-24. GitHub and GitLab sign in in the browser. The other four work with an access token today and stand in a second row; each one moves to the first row by itself once it has a client ID. Details and registration steps: [docs/browser-login.md](docs/browser-login.md).

1. **Bitbucket** first, as the most used of the four. Its login needs a client secret, which an app on people's computers cannot keep, so this needs a small server that holds the secret and swaps the code for a token.
2. **Codeberg**: register the app; the login itself is built.
3. **Gitea**: register the app on gitea.com. A server of your own has its own registration, so the app would ask for that server's client ID.
4. **Azure DevOps**: through Microsoft Entra, which shuts out personal Microsoft accounts; the access token stays next to it for those.
5. **AWS CodeCommit**: not in the app yet, and set aside so far. Decide whether it is worth it.

Jira shares its company with Bitbucket, but is an issue tracker and no git login; connecting it would be a feature of its own.

Checked by signing in, fetching, pushing and signing out with a real account on each platform.

### M56: progress you can trust

Built 2026-12-25, for push, pull, Sync, publish, clone, uploads, commit plans, Reshape, Resplit, stacks, test runs and opening a repository. As built:
- One bar in sections (`components/progress/SectionBar.vue`), as wide as each part usually takes long, but softened (`time ** 0.4`, with a least width), so short parts still count. The app learns the times.
- A finished section breaks a barrier: bubbles in one colour drift back, a soft streak of light runs into the next section, and soft electric piano keys build up one chord, tuned pure (`src/chime.ts`). When it fails, the bar turns red and shakes, and two dull keys go down; stopping it yourself does none of that. A supersaw streak is kept for later in `src/supersaw.ts`. Off with reduced motion; sound has a switch in Settings, Accessibility.
- The drip-feed has no bar: it runs in the background for days, nobody waits for it.

Added 2026-12-19. Progress shows only where a wait is long enough to notice and the app knows how far along it is. Clone, completing a partial clone and release uploads have real bars already; this extends them and makes every bar one component.

1. One progress element with two forms:
   - continuous, for a measured amount (objects received, bytes uploaded), with the percentage;
   - segmented, for multi-step work: one block per step, each block filling when its step is done, the running block pulsing. Steps that failed or were skipped are marked in their block. Hovering a block names its step.
2. Push, pull, fetch and Sync: git's `--progress` output (counting, receiving, resolving), as cloning reads it, shown in the toolbar button or a thin line under the toolbar, never in a dialog.
3. Segmented bars for multi-step work: running a commit plan, Reshape and Resplit, a drip-feed, Sync's steps (fetch, rebase each branch, push), and later M51's stack sync.
4. Slow reads (a huge history or diff, loading a big repository): a thin bar without a percentage, only once the wait passes about 400 ms.

Rules:
- Nothing appears before about 400 ms, so quick actions never flash a bar.
- A percentage or a filled block only when git or the app really knows it; never a timed animation, never a bar parked at 90 %.
- One bar per thing; a dialog that shows progress hides the toolbar's for the same work.
- Quick single commands (checkout, stage, commit, rename, tag) and single forge requests show only the button's busy state.

### Later ideas (not scheduled)

### M58: support switch and sharing

Added 2026-12-26. For people who want to tell others about the app; nothing happens unless they ask for it.

1. **Support Git Manager** in Settings, with two switches, both off by default:
   - *Mention it in pull requests and releases*: a line at the end of the text, with the logo and a link, "Created in Git Manager". Merge requests on GitLab too.
   - *Mention it in commits*: a last line such as `Created-in: Git Manager (link)`, a trailer like `Co-Authored-By`. Commits cannot show pictures. A switch of its own, because a commit's text stays in the history and everyone on the team sees it.
2. **Share Git Manager** in Settings and the action menu: LinkedIn, Bluesky, Mastodon, Reddit and Copy text. It opens the site in the browser with what the site accepts filled in; the person posts there. LinkedIn takes only the link, so the text is copied for pasting. Mastodon asks for the person's server.

Rules:
- The line can be seen and taken out before anything is sent: in the text box of a request or release, under the message of a commit (so that it does not mix with drafts and suggestions), as a checkbox in the review sheet.
- Only commits written new in the app get it. Reshape, moving, rebasing and other rewrites never add it, and never to someone else's commit.
- Never twice in one text.
- No sign-in for sharing, no counting, no reminders to turn it on.

Decided while building the switches (2026-12-26): commit plans and scheduled commits get the line too, since both show it first; the logo comes from the `v1.0.0` tag, whose address never changes. Editing a release that exists adds nothing.

### Later ideas (not scheduled)

From the Phase 8 brainstorm and the research, not sorted in yet:
- Conflicts stored in commits, with a structured, syntax-aware merge (mergiraf) inside the in-memory operations; needs M50. Resolution stays in the IDE.
- A query bar for commit sets (`mine() & ~empty()`), saved as smart folders in the sidebar.
- A "my work" home view: my stacks with PR and CI state, trunk folded away.
- Virtual lanes (GitButler): two branches applied to one work tree at once.
- Removing a secret or a large file from all history, with a map from old to new hashes.
- Agents as first-class: a worktree per agent, its commits regrouped (M53) before a PR.
- Suggested cleanups prepared overnight by the queue, never applied on their own.
- Backing up local stacks and snapshots to hidden refs on a private remote.
- Compare pins: pin two commits or branches and compare them read-only (R5, after DaVinci Resolve's timeline comparison).
- A send-state bundle: a verified `git bundle` with a list of what leaves the machine; branches marked local-only that a push refuses (R9, after Fossil's private branches).
- A read-only review of a commit range before opening a PR, and a structural diff toggle (R4; Difftastic).
- Why a line exists, across moves and rebases (R5); needs M50.
- History as it would look with a commit replaced, read-only through `git replace` (R13).
- Opening a repository on another machine over SSH (R11; Sublime Merge users keep asking).
- Custom commands with the same preview and undo as built-in ones, never a blind shell (R11).

## Rework: frontend MVVM (planned 2026-12-20)

A rework, not a milestone: it changes how the frontend is built, not what the app does, and runs beside the milestones.

Added 2026-12-20, from the class diagram of the whole app (`docs/architecture/class-diagram.html`). Today 138 of 282 views read Pinia stores directly, five call `api` themselves and five import Tauri; stores call the backend 100 times between them (`operations.ts` alone 26). Only the dialogs have view-models (25 `.ts` files such as `merge.ts`). The aim: the view is separate, so the UI can change without the backend changing with it.

Layers, decided 2026-12-20:
- **View** (`.vue`): template and bindings. It reads one or more view-models, its props, `t()`, icons, `ui/` parts and types. Never a group's store, never `api`, never `@tauri-apps`. State that is purely visual (hover, focus, an open fold) may stay in the view. Decided 2026-12-20: views, dialog state and menus may read the UI stores (`dialogs`, `menu`, `ui`, `notices`, `sidebar`, `sidebarSections`), which no backend group owns.
- **View-model**, one per group of backend functions: the groups are the command areas of the class diagram. A view-model is the only code that talks to the backend for its group: it reads its stores first and goes to the backend when they do not hold the answer, writes what comes back into them, and offers the view state (read-only) and commands. It formats for display (dates, `t()`), and turns errors into messages.
- **Stores** (Pinia): the frontend's own model, a cache and a shortcut. They keep backend data the UI already has, and state the backend never needs (selection, layout, dialogs, drafts). Plain state and getters; no `api`, no IO. A group's view-model writes its stores; any view-model may read any store.
- **Gateway** (`api.ts`, split into one file per group): the typed commands and events, nothing else. The only place that imports `invoke`, `listen` and the Tauri plugins (opener, dialog, webview drop). Its date and error helpers (`relativeTime`, `formatDate`, `errorText`, …) move to `format.ts`, since 64 views import `@/api` only for those.
- The dialog `.ts` files stay as screen state (form fields, the chosen target), and call their group's view-model instead of `api`.
- Rule for the backend: a command speaks the domain (branches, commits, requests), never a screen. Anything only the UI needs stays in the stores or `localStorage` (`persisted.ts`).

Groups, with the stores each view-model owns:

| View-model | Backend functions (class diagram, IPC shell) | Stores it writes |
|---|---|---|
| repositories | Repositories; New, clone, publish | `repos`, `thisClone` |
| branches | Branches (Clean up included) | `repo` (branch part), `branches`, `picker` |
| history | History and search | `history`, `graphSearch`, `search`, `graphColumns` |
| changes | Changes; Commit engine | `changes`, `commitPlan`, `fileTree` |
| rewrite | Commits; Rewrite (reshape, resplit, merge, redate, operation bar) | the operation part of `repo` |
| undo | Undo and archive | `archive` |
| sync | Sync and stash (fetch, pull, update from, watcher) | `repo` (status and stashes) |
| tags, worktrees, queue | one each | `tags`, `worktrees`, `queue` |
| forge | Forge (requests, pipelines, releases, avatars, author logins) | `forge`, `forgeWork`, `releaseFiles`, `authors` |
| accounts | Profiles | `profiles` |
| app | Settings and platform (IDE, updates, git log, feedback) | `settings`, `settingsForm`, `updates`, `gitLog`, `feedback` |

`dialogs`, `menu`, `ui`, `notices`, `sidebar` and `sidebarSections` are UI state with no backend group: any view-model may write them. `operations.ts` holds actions of almost every group; each group's step takes its actions out, and the file is gone at the end. `repo` is shared by four groups today; it splits along those lines when the last of them moves.

Steps:
1. `src/layerRules.test.ts`, in the style of `styleRules.test.ts`: views import no store, `api` value or `@tauri-apps`; stores import no `api` value and no view-model; only the gateway imports Tauri; a view-model calls only its own group's gateway file. Files not moved yet are on an allow-list that each step shortens. **Done 2026-12-20**: the allow-list is a count per rule (`LEFT`, as in `styleProgress.test.ts`) that may only go down; a failing count names its files. Starting counts: 16 files use Tauri outside the gateway, 74 take values from `@/api`, 135 views and 37 dialog/menu files read stores, 22 stores do IO.
2. The gateway split and `format.ts`, re-exported from `api.ts` so nothing else changes yet. The five views that use Tauri go through a small `platform` part of the gateway. **Done 2026-12-20** for the split: 13 files in `src/gateway/` (`tagsApi`, `branchesApi`, ...), `src/format.ts`, and `api.ts` now only re-exports them. `platform.ts` came with worktrees.
3. One group end to end as the template: tags (a store, a dialog, a sidebar section and 6 backend calls). **Done 2026-12-20**: `src/viewmodels/tags.ts` (`useTagsVM`); the tags store keeps only state and its getters; TagsSection, TagRow, CheckTagsButton, the New tag dialog and the tag, remote and commit menus use the view-model. ReleaseRow, the release dialog and the release menu still read the tags store; they move with forge.
   **Worktrees done 2026-12-20**: `src/viewmodels/worktrees.ts`; the section, row, branch mark, New worktree dialog and the worktree, branch, commit and tag menus use it. Revealing a folder goes through `src/gateway/platform.ts`, which any view-model may call. Open in IDE for a worktree needed the app group, so `src/viewmodels/app.ts` started early with only `openInIde`.
   **Queue done 2026-12-20**: `src/viewmodels/queue.ts`; the Queue view, its items, the tab badge, `App.vue` and the Schedule dialog use it. The `queue-ran` event comes through `queueEvents.ran` in the queue gateway, the first event to move there.
   **Undo done 2026-12-20**: `src/viewmodels/undo.ts` holds undo, redo and the Archive; the archive store keeps only its entries. The toolbar's and the app menu's Undo and Redo, the Archive section and its rows use it; `undo` and `redo` left the operations store. The Archive reloads only while its section is shown: the section calls `followArchive()`, whose watch ends with the component.
   **Accounts done 2026-12-20**: `src/viewmodels/accounts.ts`; the profiles store keeps the profiles and the Accounts forms' state. Settings › Accounts, the toolbar's account button and the settings form use it, and the clone, new repository and publish dialogs get their profiles from it. The forms bind to the view-model with v-model through `storeToRefs`. Sign in again belongs to forge, so `src/viewmodels/forge.ts` started early with only `signInAgain`. Then worktrees, queue, undo, accounts, forge, repositories, app, history, changes, branches, sync, and rewrite last, which empties `operations.ts`.
   **Forge done 2026-12-20**: `src/viewmodels/forge.ts` holds what the forge store, the forge work store (deleted), the authors store and the release-files store used to do: loading and polling, sign in, requests, pipelines, releases and their uploads, author pictures, and the sidebar's filtered lists. The forge, authors and release-files stores keep only state. The Create pull request, Run pipeline, New workflow, New release and Attach files dialogs, the Pipelines + menu, ForgeError and AvatarImg call the view-model; the files form no longer takes the repository path. `src/viewmodels/branches.ts` started early with `reloadBranchInfo`, which forge's load uses. `gateway/platform.ts` gained `openUrl` and `pickFiles`, `gateway/forge.ts` gained `forgeEvents.upload`. Left over: `operations.ts` still pushes a branch itself, and the tags and sidebar-sections stores still read the forge store.
   **Repositories done 2026-12-20**: `src/viewmodels/repositories.ts` loads the list, opens, adds (picked or dropped folders), removes, makes, clones, completes and publishes repositories, and reads This clone again after every refresh. The repos and this-clone stores keep only state (the repos store still persists the last path and opened worktrees). The New repository, Clone, Complete clone and Publish dialogs, the repository menu, the drop overlay and every view that read the open repository use it. `gateway/platform.ts` gained `pickFolder`, `inDocuments` and `onFolderDrop`; `gateway/repositories.ts` gained `repositoriesEvents.cloneProgress`. Left over: other stores, menus and composables still read the repos store's `current`, which is fine (it is state).
   **App done 2026-12-20**: `src/viewmodels/app.ts` loads and saves settings, names the IDE, zooms, applies the theme to the window, and logs every error shown (it watches the notices store's new `failures` counter, so `notices.fail` stays plain state). It has four parts the views read by name: `form` (the Settings view: drafts, IDEs, branches, About), `updates`, `gitLog` and `feedback`. The settings, settingsForm, updates, gitLog and feedback stores keep only state and getters; settingsForm keeps its pure helpers (`savedValues`, `patched`, the validators). `theme.ts` and `zoom.ts` no longer touch Tauri: the view-model follows the theme (`followTheme`) and applies the zoom. Links, the folder field and the git log folder go through it. `gateway/platform.ts` gained `setWindowTheme` and `setZoom` (and `pickFolder` a start folder), `gateway/app.ts` gained `setTitleBarColor`, and `viewmodels/branches.ts` gained `branchNamePreview`. The name preview now asks only when the pattern or word count changes. Found, not changed: every settings save checks for updates again and reloads the archive, because those watches compare a new array each time. Left over: `useAutoSync` still listens for `repo-changed` itself (sync's step).
   **History done 2026-12-20**: `src/viewmodels/history.ts` selects commits and loads their details, previews files below the graph, highlights the hovered branch, and shows branches, stashes and commits picked elsewhere. It has three parts: `graphSearch` (Ctrl+F), `search` (search everything, Ctrl+P) and `columns`. The history, graphSearch, search and graphColumns stores keep only state and getters (search keeps its result types). The commit menu gets details and `useDiff` a commit's file diff through it; the repositories view-model scrolls the graph up with `scrollToTop`, and DiffBar closes a preview with `closeOnePreview`. Left over: the graph's pages, folds and reloads stay in the repo store's refresh, which moves with sync; search everything still switches branches and opens files through the operations store.
   **Changes done 2026-12-20**: `src/viewmodels/changes.ts` keeps the commit message per repository (drafts in storage), stages and unstages files and lines, suggests messages and what to stage, gets a work tree file's diff and removes a stale lock file. It has two parts: `plan` (works out Suggest split in the background, commits, opens the review sheet; the review sheet and the resplit board ask it for messages, to apply and for branch suggestions) and `tree` (collapsed folders of every file tree). The changes, commitPlan and fileTree stores keep only state and getters; `fullMessage` is a getter there. Left over: the list of changed files is still loaded by the repo store's refresh (sync), and what follows a commit (`committed`) still goes through the operations store (rewrite).
   **Branches done 2026-12-20**: `src/viewmodels/branches.ts` reads out the branch part of the repo store (branch info, roles, stray commits, group counts, which it now loads itself after every reload), stars and sorts, switches (offering a branch first when leaving a detached HEAD), creates, renames (also a branch dropped on a folder), deletes local and remote branches, sets parents and branch-off, starts and closes periods and promotes. The branch, Clean up, parent and merge dialogs and the review sheet ask it for names, name problems, creating, renaming, parents, Clean up's candidates, deletions and restores. Its `picker` part (the toolbar branch picker) is in `branchPicker.ts`; the picker and branches stores keep only state and getters. Left over: actions still run through the operations store's `run` (rewrite); checking out a tag or SHA from the picker goes through the operations store (rewrite). Along the way the views and dialogs that imported `@/api` only for helpers now import them from `@/format`.
   **Sync done 2026-12-20**: `src/viewmodels/sync.ts` reloads everything (`refresh`), only the changes (`refreshStatus`), forgets a repository (`reset`), fetches (asked or in the background), pulls, updates from a base, stashes (apply, drop with Restore, the stash dialog, "Stash and continue"), and keeps the repository current without a click (the file watcher, focus and the remote checks: `useAutoSync` now only starts and stops it). The `repo-changed` event is `syncEvents.repoChanged` in the gateway, so nothing outside the gateway uses Tauri any more. The graph's pages and folds moved to the history view-model, which shares sync's reload token so a later reload still takes over a relayout. The repo store keeps only state and getters. Push is forge's (`useForgeVM().push`). Decided: a group asks for a reload by calling `useSyncVM().refresh()`; `refresh` gathers each part through the view-model that owns it (`loadBranchInfo`, `loadGraphPage`, `loadStatus`, `loadOperationState`) and hands it back to it. Left over: actions still run through the operations store's `run` (rewrite), and pull sets its `busy`.
   **Rewrite done 2026-12-20**: `src/viewmodels/rewrite.ts` runs every action that changes the repository (`run`: the notice, "Stash and continue", the reload after it; `busy` is now repo store state), the operation in progress and its bar (message, title, Continue, Abort), merge (and what follows it), resplit, moving stray commits, reshape and reorder, revert, reset, check out, move and copy, and what follows a commit. The merge, reshape, redate, resplit and move/copy dialogs and the commit menu ask it for previews, checks and applying. Copying text and opening the repository in the IDE went to the app view-model. `src/stores/operations.ts` is gone, and no store calls the backend any more (`storesDoingIO` 0). Every group now has its view-model.
   **Rework done 2026-12-20**: every count in `layerRules.test.ts` is 0. Views, dialog state and menus may read the UI stores (`dialogs`, `menu`, `ui`, `notices`, `sidebar`, `sidebarSections`); the rules skip those and still count every other store. The 14 dialogs and menus that read `repos.current` now read `useRepositoriesVM().current`, and the release menu reads `useTagsVM().rows`. The `WORK_TREE` and `NOT_DOWNLOADED` markers are re-exported by the history view-model, so nothing takes a value from `@/api`; `api.ts` stays as a barrel of types.
4. When the backend sends `state-changed` events (the class diagram's target tab), the gateway turns them into store invalidations, and the view-models stop calling `refresh()` after each action.

Same rules as M40: no change in behaviour; `vue-tsc`, `vitest` and the browser build with mock data (`src/dev/mock-ipc.ts`, which mocks at the `invoke` level, so the split does not touch it) pass after each group; one commit per group.

Done when the allow-list is empty.

Decided 2026-12-20: a view-model is a Pinia setup store in `src/viewmodels/`, named `use<Group>VM` with the store id `<group>VM` (devtools and one instance for free, and tests already set up Pinia). Until another group has its view-model, a view-model calls that group's store actions (tags calls `history.selectAndReveal`, `repo.refresh` and `operations.run`).

Decided 2026-12-20: a view-model asks another group to reload by calling that view-model; a full reload is `useSyncVM().refresh()`, until step 4 makes it events. The M36 rule that views "read Pinia stores and take only a prop naming the item" becomes: views read view-models, and still take only that prop.

## Rework: backend services and cache-first (planned 2026-12-20)

A rework, not a milestone: it changes how the backend is built, not what the app does, and runs beside the milestones. Branch `rework/backend`, from `rework/mvvm` (its last step finishes the frontend rework's step 4).

Added 2026-12-20, from the class diagram's Target tab (`docs/architecture/class-diagram.html`). Today: 158 commands in `lib.rs`, each a closure on tokio's blocking pool; 42 modules of free functions with no repository object; nothing orders or limits the work per repository (git's `index.lock` and one fetch mutex are the only guards); reads go back to git on every call, except the graph's walk cache; 34 process-wide statics; app data in JSON files (`settings.json`, `repos.json`, `profiles.json`, `queue.json`) and caches in more (forge status, `remote-tags.json`); 15 modules borrow `state_dir`, `read_json`, `write_json`, `now`, `ensure_idle` or `current_branch` from `reshape.rs`. The aim: services with clear jobs, the work spread over threads by kind, and every read answered from a local database first.

Decided 2026-12-20:
- Services live inside the app, not as separate processes: one service per group, the same groups as `src/gateway/` and `src/viewmodels/` (repositories, branches, history, changes, rewrite, undo, sync, tags, worktrees, queue, forge, accounts, app). The commit engine stays one service the changes service calls.
- The database holds the caches (what git and the forge said: branches, graph pages, status, requests, checks, author logins, avatars, remote tags) and the app's data (settings, repositories, profiles, the queue). Undo, redo, the archive and operation state stay in each repository's `.git` folder: they go with the repository and must survive a crash.

Layers:
- **Commands** (`src-tauri/src/commands/<group>.rs`, out of `lib.rs`): thin adapters. They take the IPC arguments, look up the repository, call one service method and return its result. No work of their own.
- **Services** (`src-tauri/src/services/<group>/`): own their group's work and state. A service gets what it needs passed in (the repository context, the git runner, the store); it keeps no process-wide statics. Today's modules move under the service that owns them (`tags.rs` into `services/tags/`), boxes in boxes.
- **Repository** (`RepoCtx`, `RepoHandle`): one per open repository, holding its paths, its write lane (one write at a time, in order), a limit on parallel git reads, and its refs fingerprint.
- **Git runner** (`git.rs`, behind a `GitRunner` trait): the only place that starts git. Tests can swap it.
- **Store** (`CacheStore` trait, SQLite through `rusqlite` with WAL): `app.db` in the config dir for the app's data, `cache.db` in the cache dir for everything that can be rebuilt (deleting it only makes the next start slower). One writer thread, many readers. The headless queue (`--run-queue`) opens the same `app.db`, which replaces its lock file.
- **Events**: `state-changed` with the repository, the domain (branches, graph, status, operation, stashes, forge, ...) and a version, so the frontend reloads only what changed.

Threads, by kind of work: writes to one repository go through its write lane; git reads through that repository's bounded read pool; graph layout, the commit engine and tree-sitter on a small CPU pool (`rayon`); forge HTTP as async tasks with a limit per account; SQLite writes on its one writer thread; the watcher, the queue and the refresh scheduler as long-lived tasks.

Steps:
1. `src-tauri/src/checks/layer_rules.rs`, a test in the style of `src/layerRules.test.ts`: a count per rule (`LEFT`) that may only go down, naming its files when it fails. Rules: git started outside the git runner (today `ide.rs`, `queue.rs`, `updates.rs`, `watch.rs` use `Command::new`; IDEs and the scheduler may stay platform calls), modules using `reshape`'s helpers (15), process-wide statics outside the service registry (34), commands with work of their own, JSON files read or written outside the store.
   **Done 2026-12-20**: `src-tauri/src/checks/layer_rules.rs` (dev-dependency `regex`), run by `cargo test`. Starting counts: git started outside the runner 0 (the other `Command::new` calls start IDEs, `schtasks` and `winget`), modules using `reshape`'s helpers 15, process-wide statics 29 (the log sink and the panic hook's crash folder stay, listed in `STATICS_ALLOWED`), commands with work of their own 18 (an `if`, `match` or loop, or more than two statements), modules with their own JSON files 7 (settings, repos, profiles, queue, authors, forge's cache, remote tags; undo, operation state, crash reports and the IDEs' own files are listed in `JSON_ALLOWED`). Avatars are image files in the cache dir; step 4 moves them too, though no rule counts them.
2. `RepoCtx` and the `GitRunner` trait around `git.rs`; untie the `reshape` knot by moving its helpers into `repo_state`. No change in behaviour.
   **Done 2026-12-20**: `src-tauri/src/core/repo_state.rs` holds the nine helpers every module that changes a repository needs (`now`, `git_path`, `state_dir`, `read_json`, `write_json`, `current_branch`, `kind_in_progress`, `ensure_idle`, `ensure_clean`), moved out of `reshape.rs`; 15 modules and the fixture tests import them from there (`reshape_helpers` 0, and the rule now checks all nine). `src-tauri/src/core/repo_ctx.rs` has the `GitRunner` trait, `GitCli` (the real git through `git.rs`) and `RepoCtx` (path, runner, git dir and state folder each asked once, shared by clones); its tests run it with a recording runner and check its state folder is the one `repo_state` uses. Nothing calls it yet: a new rule, `git_calls_without_ctx`, counts the 40 modules that still run git with a bare path, and step 3 moves them with their group. Not moved: `worktrees::checked_out_elsewhere`, which needs the worktree list; the undo–worktrees cycle stays until those groups are services. Still to do: the `--bench` baseline, which must be recorded before step 5 (steps 1 to 4 change no behaviour).
3. The service registry (`AppServices`, Tauri managed state) and `commands/<group>.rs`, one group at a time, tags first as the template, as in the frontend. Each group's statics move into its service.
   **Tags done 2026-12-20**: `src-tauri/src/services/tags/` (moved from `tags.rs`) runs git through a `RepoCtx` (`ctx.run`, `ctx.rev`, `ctx.state_dir`); `src-tauri/src/commands/tags.rs` holds its 8 commands, each getting the context from `AppServices` (`services/mod.rs`, Tauri managed state) and calling one service function. `AppServices::repo(path)` hands out one context per repository for the session, so its git dir and state folder are looked up once. A group with no state of its own stays a module of functions on `&RepoCtx`; a group with state gets a struct in `AppServices`. `fetch_all` and `background_fetch` refresh the remote tags through the registry too. `RepoCtx` gained `rev`, and makes sure the state folder exists on every call, as before. New: `commands::testing` sends real IPC calls through Tauri's mock runtime (dev-dependency `tauri` with `test`), so each group's commands are tested with the frontend's argument names, the managed state and the errors the frontend sees; tags' test creates, lists and deletes a tag in a real repository. The layer rules' allow-lists now match paths under `src/` (every service is a `mod.rs`). Counts: `git_calls_without_ctx` 39.
   **Folders done 2026-12-20** (asked for by Lea: the backend as readable as the frontend): every module moved, with `git mv` and no code changes inside, into `src-tauri/src/commands/`, `services/<group>/` (the 13 groups; the commit engine, `commit_plan`, is `services/changes/engine/`), `core/` (git, the repository's context and state, logging, redact) and `checks/` (the layer rules, the fixture tests, `--bench`). Each folder has a short README saying what lives there and whether its group is converted. `lib.rs` re-exports every module under its old name (`crate::graph`), so the move changed no code; each group's conversion switches its callers to the folder paths and drops its line there. Only `queue.rs`'s `include_str!` of `tauri.conf.json` needed a longer path. The layer rules match the new paths.
   **Worktrees done 2026-12-20**: `services/worktrees/mod.rs` (was `worktrees.rs` in the folder) takes a `&RepoCtx`; the other worktrees' folders are run through `ctx.at(folder)`, a context for another folder of the same repository with the same git runner (new on `RepoCtx`). Its 6 commands are in `commands/worktrees.rs`, with an IPC test that adds, lists, inspects and removes a worktree. Merge, sync and undo, not converted yet, open a context for their path to ask `checked_out_elsewhere`. Counts: `git_calls_without_ctx` 38.
   **Queue done 2026-12-20**: the first group with state. `services/queue/mod.rs` is a `Queue`, the queue in one config dir; `AppServices` holds the app's (from `config_dir_without_app`, the folder the headless `--run-queue` mode already used, so no `AppHandle` is needed and the commands work from the first call). Adding to it takes the repository's `&RepoCtx`; each item runs in a context for the repository it names. `Queue::state` (the list plus the scheduled task) and `run_now` (make due, run, keep the task in step) and `keep_running` (the open app's 20-second loop) moved out of `lib.rs`. Its 8 commands are in `commands/queue.rs`; `queue_run_now` is generic over the runtime because it emits `queue-ran`. Tests: `AppServices::with_config_dir` gives a queue its own folder and no Windows scheduled task (`Queue::without_scheduler`), and `testing::App::with` takes those services; the IPC test lists, pushes on "run now" to a real bare remote, clears and refuses. Counts: `git_calls_without_ctx` 37, `commands_with_work` 17.
   **Accounts done 2026-12-21**: `services/accounts/mod.rs` (was `profiles.rs`) has `Accounts`, the saved profiles in one config dir, kept in `AppServices` beside the queue. Reading and writing a repository's identity takes its `&RepoCtx`. Signing in (`add_account`, `valid_login`, `host_named`) moved from `hub.rs` to `services/accounts/sign_in.rs`. Its 6 commands are in `commands/accounts.rs`. Listing, saving and deleting profiles ran on the main thread, one at a time; they now run off it like every other command, so a lock in `Accounts` keeps two changes from overlapping. The repositories commands that need profiles (new, clone, the clone list) read them from `AppServices`. The IPC test saves, uses and deletes a profile; of signing in it checks only the refusals, since the rest needs Git Credential Manager and a host. Counts: `git_calls_without_ctx` 36, `commands_with_work` 16.
   **The whole backend on `RepoCtx`, done 2026-12-21**: every function that took a repository path takes a `&RepoCtx` now, and every git call goes through it; `git.rs` is only the runner. Its small reads (`rev`, `commit_of`, `branch_tip`, `is_ancestor`, `subject`, `git_dir`) are methods of `RepoCtx`, removing a stale lock file moved to `core/repo_state.rs`. The git dir is asked once per context, so checking for an operation in progress no longer starts git five times. The groups below still have their commands in `lib.rs`, which opens a context per call until they move. Count: `git_calls_without_ctx` 0.
   **Every command in `commands/`, done 2026-12-21**: the 129 commands left in `lib.rs` moved to their group's file and take their context from `AppServices`. `lib.rs` only starts the app now.
   **Undo and history done 2026-12-21**: `core/shared.rs` is new: what a service remembers while the app runs (caches, locks, what is running) is a struct of its own, reached with `ctx.shared::<T>()`; all contexts of the app share it, a test's contexts have their own. `Contexts` (`core/repo_ctx.rs`) is the registry of contexts, held by `AppServices` and by the queue, so a queued item sees the same state as a click. Undo keeps its running operations there, history its graph walks and which commit-graph files it brought up to date; the queue counts its own ids. `undo.rs` became `services/undo/mod.rs`. `commands/mod.rs` has a `TestRepo` for the IPC tests. Counts: `statics` 24, `commands_with_work` 15.
   **Branches and rewrite done 2026-12-21**: the branching rules and GitHub's default branches moved from statics to the shared state; `AppServices::use_settings` installs the rules on start and after every load or save. `branches.rs` became `services/branches/mod.rs` and took over what two commands did themselves: creating a branch under a parent, and counting a branch's independent groups. Rewrite had no state; its 21 commands were thin already. IPC tests cover both groups. Counts: `statics` 22, `commands_with_work` 12.
   **Sync and changes done 2026-12-21**: `RepoWatcher` in `AppServices` watches the open repository; the lock that keeps two fetches apart is in the shared state (`exclusive` takes the context). `autosync::fetch_all` and `autosync::check` fetch and then ask for the remotes' tags, which two commands did themselves. `sync.rs` and `changes.rs` became their folder's `mod.rs`. The symbol reader's four statics are one, `GRAMMARS` (compiled grammars and queries), which stays: it is the same for every app and repository, and the reader is functions on text; it is on the rule's list of exceptions. The IPC tests can listen to events (`App::listen`), so `repo-changed` is tested from a file change to the window. Counts: `statics` 16, `commands_with_work` 10.
   **Forge and repositories done 2026-12-21**: the forge's nine statics (host rules, tokens, sign-in lock, HTTP agents, answers, rate limits, stop flag) and cloning's stop flag are in the shared state. What the user clicked runs with `ctx.interactive()`, which lets Git Credential Manager show its window; before, a thread-local said so. `Repositories` in `AppServices` keeps `repos.json` (it was `repos.rs` on the app handle) and does what the create, clone and clone-list commands did themselves; changes to the file now wait for each other. `AppServices::cache_dir` is the folder for copies of what the hosts answered. IPC tests get a config folder of their own, and `AppServices::new` refuses to run in tests: it is the config of the app installed on the computer. Requests to a host are tested against the stub in `fixture_tests.rs`, not over IPC. Counts: `statics` 5, `commands_with_work` 6.
   **App done 2026-12-21, and with it step 3**: `Application` in `AppServices` has the app's own files in the config dir (settings, logs, crash files) and does what six commands did themselves; the IDE list and the newest releases are in the shared state. The old module names in `lib.rs` (`crate::graph`) are gone, every path names its folder, and `lib.rs` only starts the app. A new rule, `contexts_of_their_own`, keeps production code on the app's contexts. Not tested over IPC: the title bar's color and opening the log folder, which need real windows. Left in `core/git.rs`: three statics (the git program, the Git log's calls, whether file contents may be downloaded), for step 5, which reworks the runner. Open: two forge tests in `fixture_tests.rs` fail now and then because Windows closes a connection to their local stub (seen three times, cause not found; not the way the stub closes, which 200,000 requests did not fail on). Counts: `statics` 3, `commands_with_work` 0, `contexts_of_their_own` 0, `own_json_files` 7 (step 4).
4. The store: `app.db` and `cache.db`, with numbered migrations. Settings, repositories, profiles and the queue move in first, imported once from their JSON files (kept, renamed `.imported`, for one version). Then the caches that already exist: forge status, remote tags, author logins, avatars, IDE detection, update checks.
   **Done 2026-12-21**: `src-tauri/src/core/store/` has `Db` (`rusqlite`, SQLite built in), the tables as numbered SQL files, and the import of the JSON files. `app.db` has settings, repositories, profiles and the queue; `cache.db` has forge status, author logins, remote tags, avatars and the newest releases (these now also survive a restart, for the six hours they count as fresh). Services get `app.db` when they are made and reach `cache.db` through `ctx.cache()`; the SQL is in the service that owns the table. Each JSON file is read once, in one transaction, and renamed `.imported`; to go back to an older version, rename them back. One that is not valid is left alone and reported as before. The queue's lock file is gone: each change is a transaction that other processes wait for.
   Different from the plan: changes go through one connection behind a lock, not a writer thread, since every caller waits for its result anyway; there is no `CacheStore` trait, since tests use a database in memory. IDE detection stays in memory: it takes 50 ms, and a saved answer would miss an IDE installed since; it can move in with step 6, which answers first and looks again after. The old cache files (`forge/`, `author-logins/`, `avatars/`, `remote-tags.json` in each `.git/git-manager`) are not read or deleted; remove them and the `.imported` files one version later. Counts: `own_json_files` 0, new rule `databases_outside_store` 0, `statics` 3.
5. The write lane and read pool per repository, and the CPU pool. Every action that changes a repository goes through its lane.
   **Done 2026-12-21**: `src-tauri/src/core/lanes.rs` gives each repository a write lane (one change at a time, in the order asked), a fetch lane, and a limit of git processes that read it at once (as many as the cores, 4 to 8). Its linked worktrees share them; they are found by the shared git dir, without a git call. An action takes the lane on its first line (`let _lane = ctx.write_lane();`) and may call others that do; two actions at once now wait for each other instead of one failing on `index.lock`. Fetches and pushes stay outside, so a slow push does not hold up a commit; fetches in different repositories no longer wait for each other. Every git call passes `RepoCtx::in_lane`, which in the tests fails a change made outside the lane (in the app it logs a warning); that found "Suggest staging", which was missed by hand.
   Fixed on the way: asking for the operation state, the undo log or the redo list also tidies them, and could do so in the middle of an action (an undo entry of a pull with rebase could be dropped just before git started). They now tidy only when nothing is changing. The Git log panel no longer counts `git config <name>` as a change.
   `core/cpu.rs` is a `rayon` pool with half the cores (2 to 8), used through `ctx.compute(..)`: the graph's layout, and reading the changed files' code for the commit plan, commit messages and branch suggestions, several files at a time. The old and the new code gave the same 1,220 and 190 units on two real changes. Git's last three statics are fields of `GitCli`, one per app: where git is, the Git log's calls, and `ctx.downloading(..)` for reads that may download. Count: `statics` 0, so every rule is at 0.
   `--bench` has two new steps, everything asked at once as when a repository opens, and the commit plan. Before and after (median): opening a generated repository with 30,000 commits and 200 branches 924 and 925 ms, this repository 895 and 855 ms; its commit plan with 107 changed files 3,685 and 2,533 ms; the other steps are the same within the noise. Almost all of the rest is starting git, about 50 ms a call, which step 6 avoids. Read limits of 2, 4, 8 and 16: 1,274, 901, 843 and 836 ms.
   Not here: forge requests as async tasks with a limit per account, and the refs fingerprint of each repository, which step 6 needs.
6. Cache-first reads: branches, status, operation state, stashes and graph pages come from `cache.db` by refs fingerprint at once, marked stale when old, and are recomputed in the background; the graph's walk cache becomes the first one kept in SQLite. When a recompute finishes, `state-changed` goes out.
   **Done 2026-12-21**: `src-tauri/src/core/saved.rs` keeps the last answer of five reads per repository in `cache.db` (branches, graph, status, operation, stashes), each with a version that goes up when the answer changes. The window says what it accepts (`since`): the true answer (after every action, as before), any saved one (when a repository opens), or the version `state-changed` told about. A saved answer that is given on opening is marked stale and git is asked in the background; then `state-changed` (`repo`, `domain`, `version`) goes out, also when nothing changed, so the window knows that it was checked. A slow read never replaces the answer of one that started later. The graph saves what its rows are laid out from and the walk's newest 2,000 commits (`services/history/graph/saved_walk.rs`); folds and stash rows are laid out for each request.
   The refs fingerprint (`core/refs.rs`) is made from the files in the git dir, without git: refs by name, size and time, HEAD, the reflogs of HEAD and the stash, `packed-refs`, `shallow` and the config files. While it is the same, a reload takes the branches and stashes from `cache.db`, and the graph asks git only for the work tree. It does not see files a config includes, nor the system-wide config; it also changes once a day for those. On a detached HEAD with unsaved work the branches are always read, since that is what keeps the work.
   In the window, opening a repository calls `refresh({ saved: true })`: the saved state shows, and `src/viewmodels/savedCheck.ts` waits for the five events and reloads the parts whose version is another one. The mock shows it with `?saved`.
   `--bench` has two new steps. Until a repository shows, median before and after: 30,000 commits and 202 branches 902 and 13 ms (checked by git after 274 ms), this repository 849 and 10 ms (624 ms). This is the backend's time with no ref moved since; the time before includes three smaller reads (worktrees, remote tags, the selected commit), which still ask git when they are shown. A reload without a moved ref takes 215 and 576 ms, nearly all of it `git status`.
   Decided: `state-changed` says only what changed, not the new data. Answers of repositories not opened for 90 days are deleted, and one of more than 8 MB is not saved.
   Not here: forge requests as async tasks with a limit per account (from step 5), and IDE detection from `cache.db`, which takes 50 ms and is not asked for on opening.
7. The frontend rework's step 4: the gateway turns `state-changed` into reloads of just that domain, and the view-models stop calling `refresh()` after each action.
   **Done 2026-12-21**: no action asks for a reload any more. The backend looks at the open repository again by itself (`src-tauri/src/services/sync/look.rs`): when an action gives its write lane back, after a fetch or push (`core/touched.rs`), when the watcher sees something change outside the app, and when the window asks. There is one look at a time; what happens during one is covered by the next. Then one `state-changed` goes out with the version of each part that was asked about. In the window, `src/viewmodels/shownState.ts` knows which version of each part is on screen, loads the others from `cache.db` and shows them together. While a dialog is open or an action runs, that waits. `savedCheck.ts` and the `repo-changed` event are gone.
   What needs the new state right after an action (selecting the new commit) waits with `settled`. `refresh()` is left for opening a repository, focus and Sync. Worktrees, tags on the remotes and the Archive are not saved; they are read again after every look at everything.
   Different from the plan and from step 6: one event for each look instead of one for each domain, so a commit shows its history, branches and changes in the same moment. An answer may be 32 MB instead of 8 before it is not saved, since the window now loads from there after every action. The refs fingerprint also counts the linked worktrees and what they have checked out: otherwise a worktree made in a terminal would not show.
   `--bench` has a new step, a look after an action and loading all five parts. Median: 341 ms for 30,000 commits and 201 branches, 268 ms for this repository; loading is about 5 ms of it, the rest is git. An action's result shows about as fast as before (a full reload takes 340 and 275 ms); what is saved is loading and drawing the parts that did not change. In the preview, staging a file loads only the changes, and popping a stash only the graph and the stashes.

   With this the rework's steps are all done. Left for later: forge requests as async tasks with a limit per account, IDE detection from `cache.db`, and one version from now, removing the `.imported` files and the old cache folders.

Same rules as M40: no change in behaviour until step 6; `cargo test`, `cargo clippy`, `vue-tsc`, `vitest` and the browser build with mock data pass after each step; one commit per step or group. `--bench <repo>` times opening a repository before step 1 and after step 6.

Done when every count in `layer_rules.rs` is 0 and a repository opens from `cache.db` before git has answered.

## Appendix: original v1 design (2026-12-08)

The scope and sketches that M1 to M5 were built from, kept for reference.

### Must-haves for v1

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
| Account profiles, assigned per repo (name, email, GitHub login) | Several GitHub accounts; commits and pushes must use the right one |
| PR and CI status per branch, "Create PR" | Kept from GitHub Desktop; knowing whether a branch is ready to merge |
| "Open in WebStorm" for files, diffs and conflicts | Diffs and conflict resolution stay in the IDE |

### Screens (rough wireframes)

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
| [-] src/b.ts             | [x] M -10,6 +10,8 M                         |
| [ ] README.md            |     [x] + const foo = ...                     |
|                          |     [ ] + console.log(foo)                    |
| Message: [............]  | [ ] M -40,3 +40,4 M                         |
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

### Stack

**Tauri 2 + Vue 3/TypeScript UI, Rust backend that calls the git CLI.**

- Tauri: small installers (around 10 MB against roughly 100 MB+ for Electron), low memory, one codebase for Windows, macOS and Linux. Vue matches the existing Nuxt/Vue work. Rust handles process management, parsing and graph layout.
- git CLI rather than libgit2: rebase, cherry-pick, merge and push behave exactly as in WebStorm and the terminal, including hooks, `.gitconfig`, Git Credential Manager (which already supports several GitHub accounts per host) and SSH config. libgit2 has no interactive rebase and weaker credential and hook support, so the hardest features would have to be reimplemented. Reads that turn out slow on large repos (graph, status) can later move to `gix` (gitoxide) without changing the UI.
- Syntax highlighting with Shiki in the UI. GitHub API via the REST endpoints, with tokens from Git Credential Manager. The keychain and OAuth device flow first sketched here were replaced by the GCM decision.

Alternative considered: **Electron + Vue/TypeScript, Node backend with the git CLI** (via `simple-git` or plain `child_process`).

- For: TypeScript end to end, Chromium renders identically on all three platforms, larger ecosystem of examples.
- Against: much larger app and memory footprint; a second process model to secure.
- Tauri's main cost: it uses the system webview (WebView2, WebKit on macOS, WebKitGTK on Linux), so CSS and performance can differ per platform, and Linux WebKitGTK is the weakest of the three. For an app with simple UI this is acceptable; the graph view needs testing on Linux early.
