# Git Manager

A small desktop app for branch and history work, with diffs and conflicts handed to your IDE (WebStorm by default). Scope, screens and milestones are in [PLAN.md](PLAN.md); how to use it, with screenshots, is in [docs/HOW-TO-USE.md](docs/HOW-TO-USE.md).

Stack: Tauri 2, Vue 3 + TypeScript, Rust backend that calls the git CLI.

## Status: M16 built; M6 shakedown on real repositories pending (roadmap in PLAN.md)

- Repo switcher (list stored in the app config dir, e.g. `%APPDATA%\dev.lea.gitmanager\repos.json`)
- Branch sidebar: local and remote branches, ahead/behind, merged and stale badges
- Branch graph (lane layout in `src-tauri/src/graph.rs`, virtualized list in the UI); with uncommitted changes, a hollow row on HEAD's lane on top ("Uncommitted changes (3 files, +40 -12)", or the rebase or merge in progress) that shows the work tree's file tree and diff preview like a commit, with "Open Changes"
- Commit menu (right-click a row; every item shows its git command on hover, unavailable items say why): Create branch here, Move to branch (copied onto the branch in memory and dropped from the current one with `reset --keep`, together or not at all; only for commits of the current branch not yet on the default branch), Copy to branch (in memory, or `git cherry-pick` when the branch is checked out), Reshape from here and the Reword, Squash into previous and Drop shortcuts, Revert (`-m 1` for merges; conflicts go to the operation bar), Reset the current branch to here (`--mixed`: the commits come back as uncommitted changes), Check out this commit (detached, with a warning), Copy hash, Copy message, Open on GitHub. Right-clicking a branch label opens the branch menu
- New branch from the "+" next to Local (or Features), from "New branch from here..." on any branch, or from a commit (the name is suggested from its subject by the naming rule; under a layout the "+" starts from the current period branch or the integration branch): the name is checked as you type (git's rules, existing names, names that differ only in case, name/folder clashes), with a start point and "Switch to it" (uncommitted changes come along)
- Commit detail with a file tree and "Open in <IDE>" on every file; clicking a file splits the middle area into the graph and a read-only diff of that file (Shiki highlighting, line numbers) below a draggable divider whose size is remembered; Up and Down move between files, Esc closes the preview; merge commits are compared with their first parent and labelled
- Clean up dialog: delete merged local branches and merged or stale remote branches, with a preview of the commands and per-branch Restore
- File trees (Changes and commit detail): folders collapse (remembered per view and repo), single-child folders are joined (`src/components`), every file shows a file type icon, its status letter and `+added -deleted`, every folder the sum of its files, binary files "binary"; counts come from `git diff --numstat`, untracked files count as all added (stopping at 5000 lines, shown as `+5000+`)
- Changes view: file tree with staging checkboxes (a folder checkbox stages or unstages everything below it), syntax-highlighted hunks (Shiki), stage or unstage single lines by clicking or dragging over the gutter, hunk checkboxes, commit box with drafts kept per repo
- Suggested commit messages: "Suggest" next to the summary reads the staged diff, finds the functions, methods, classes, Vue components, constants, CSS selectors and JSON keys each changed line belongs to (tree-sitter grammars for TypeScript, JavaScript, Vue, Rust, Python, CSS and JSON), and writes a summary line ("Add highlightMatch to search.ts", "Update search and Footer (3 files)") and a per-file description of what was added, changed or removed. It only fills fields that are empty or still hold its last suggestion; once nothing is staged (the changes were committed anywhere, or unstaged), fields that still hold an untouched suggestion are cleared so it cannot land on other changes
- Split into commits: cuts all uncommitted changes, staged or not, into one block per function, method, CSS rule or top-level key (imports grouped by the code that uses them), shown as diff lines with line numbers. Blocks are grouped only on evidence: a name one block adds and another uses, the same rename in several places, a test calling changed code, lines moved between files, a manifest with its lock file; formatting-only and comment-only changes get their own commits. Blocks without evidence start under "Left uncommitted" with the reason; that column stays pinned at the left while the commits scroll. Diffs are realigned so a new function keeps its closing brace. Move whole blocks by dragging, or select lines (Shift for a range) and move only those. "Commit all" runs `git commit` (hooks included) per column; Undo takes them all back with `reset --mixed`
- Reshape: reorder (drag or arrows), reword, squash into previous with a combined message, split, or drop the commits of the current branch, either since it left the default branch ("Reshape...") or from a chosen commit ("Reshape from here...")
- Split: the rebase stops at the commit, its changes come back as uncommitted changes, and the Changes view commits them in parts starting from the original message; then Continue
- Operation bar for a rebase, merge or cherry-pick in progress: conflicts go to the IDE, then Continue or Abort
- Branch menu (right-click or "..." on a branch, or a branch label in the graph): Switch to, Check out as local branch, New branch from here, Merge into main or the current branch, Push, pull request, Resplit, Rename, Delete (warns when not merged)
- Resplit board: the commits of a branch since it left the base become cards in columns, one column per new branch; drag cards or use "Move to"; every change is checked and a commit that does not apply without an earlier one is flagged with its files; optionally delete the source branch afterwards, and optionally merge each new branch into the default branch (or the layout's start branch) with a merge commit, in board order (in memory unless it is checked out; the merges stop at the first conflict, and the new branches and the merges before it are one undoable operation). The board opens with the suggested grouping: a commit that uses a name another one adds, edits what it added or changed, or touches lines next to its edits goes on the same branch after it; the rest get a branch each, named by the naming rule from the first commit's subject. "One branch per commit" starts over, "Suggest branches" groups again. On a protected branch "Move the commits off <branch>" replaces Delete: the branch goes back to where it left the base, in the same undoable step (refused when a commit is already pushed, when commits are left out, or when uncommitted changes touch files those commits change; a checked-out branch moves with `reset --keep`)
- Default branch: a per-repository choice in Settings, Branches, else `origin/HEAD`, else the default branch GitHub reports, else `init.defaultBranch`, else `main`, `master`, `trunk` or `develop` among the local branches; Settings shows which rule decided. It drives merged badges, Clean up, resplit, Update from main and merge messages ("Merge branch 'x'" without "into main")
- Branch names: one rule per repository for every name the app suggests, a pattern (default `{type}/{name}`) and a word limit. `{type}` is feat, fix, docs, test, refactor or chore, read from a conventional prefix (`fix(ui):`), the first verb, docs words, dependency updates and version bumps; `{name}` is the subject without its verb and filler words. Settings shows the result for three example subjects as you type
- Branch layouts (Settings, Branches; off until chosen for a repository): Simple (an integration branch plus feature branches), Environments (integration, `testing`, `deploy/prod`), Time-boxed (`day/2026-12-09`, `week/2026-W50` or `sprint/<n>` work branches from the integration branch) or Custom. With a layout the sidebar groups local branches into Production, Testing, Integration, Work and Features; protected branches show a lock; Promote merges integration into testing and testing into production with a merge commit (creating the target from the source if it does not exist); "Start today's branch" creates the current period branch and switches to it; an ended period branch that is not merged gets Close, which merges it into the integration branch with a merge commit and then starts the current period. Nothing happens on its own at the end of a period
- Auto brancher, for protected branches: the commit button becomes "Commit to new branch <name>" (created at the current commit, switched to, committed there; the protected branch does not move), with "Commit to <branch> anyway" below it; after "Commit all" in the splitter, the notice offers "Move to branches", which opens the resplit board on the new commits with "Move the commits off" ticked; local commits on a protected branch that its upstream does not have get a banner with the same button (Dismiss hides it until the branch moves)
- Independent changes: a local feature branch whose commits fall into more than one group gets "N changes" in the sidebar, which opens the resplit board (checked for up to 12 branches of 2 to 40 commits, cached by tip)
- Drag and drop: a branch (sidebar row or graph label) onto a local branch opens the merge dialog; a commit row onto a branch offers Move here and Copy here; a commit of the checked-out branch onto another of its commits (those not on the default branch, up to the first merge) opens Reshape with that order; a folder dropped from Explorer or Finder is added as a repository. The pointer shows what dropping would do; Escape cancels. Built on pointer events, since HTML5 drag and drop does not work on Windows while the window accepts file drops
- Merge with a merge commit (`--no-ff`): shows how many commits come in and which files would conflict; editable message
- Account profiles (label, commit name and email, GitHub login), stored in the app config dir (`profiles.json`); "Use for this repo" writes `user.name`, `user.email` and `credential.https://github.com.username` to the repo's own config, so Git Credential Manager picks that GitHub account for pushes
- Add GitHub account (Settings, Accounts): Git Credential Manager signs in (to a given login, or through its own account picker), then `GET /user` and `GET /user/emails` prefill a new profile with the name, login and the account's `noreply` address as the commit email
- Profile pictures: cached on disk per login for a week (app cache dir, `avatars/`), shown on the toolbar account button, in Accounts, next to PR numbers in the sidebar and in the clone list; initials when there is none
- New repository (repo switcher, or the start screen): `git init -b main` in a chosen folder, an optional `.gitignore` from GitHub's templates, an optional README, the chosen profile, and a first commit; added to the repo list
- Clone (repo switcher, or the start screen): a searchable list of the signed-in accounts' and their organizations' repositories (`GET /user/repos`), or a pasted URL; the folder defaults to the parent of the current repo; `git clone --progress` with a progress bar; the profile of the account used is applied to the clone
- Publish (toolbar, for a repository without any remote): creates the repository on GitHub for the account or one of its organizations (private by default; a last step repeats owner, name and visibility before anything is sent), adds it as `origin` and pushes the current branch with upstream
- Pull requests and CI per branch: open PRs (`#12`, click to open) and a check dot (green passed, amber running, red failed; click opens the run) for the default branch, PR branches and every local branch on the GitHub remote
- Pull (toolbar, with the number of commits to pull): fetches the branch's remote, then fast-forwards; when both sides have new commits a dialog shows the counts and expected conflicts (`git merge-tree`) and offers Merge or Rebase onto the upstream; conflicts go to the operation bar; undoable
- Update from main (branch menu of the checked-out feature branch): merge the default branch in with a merge commit, or rebase onto it, from `origin/main` or `main`, with expected conflicts shown first; undoable
- Push (toolbar, with the number of unpushed commits, or "new" for a branch without upstream)
- Stashes in the sidebar: "+" stashes the changes with a message, optionally with untracked files; Apply, Pop and Drop per stash (a dropped stash can be restored right afterwards). Switching branches, checking out a commit, reverting, pulling, updating, reshaping and merging into the checked-out branch offer "Stash and continue" when uncommitted changes are in the way, and the notice afterwards offers to restore them
- Push a branch (`git push --set-upstream`, never forced) and "Create pull request..." with title and description from the commits; unpushed commits are pushed first
- Queue: "Push later..." and "Drip-feed push..." in a branch's menu and "Later..." under the commit box schedule work for a set time. A drip-feed pushes the commits the remote does not have one at a time (`git push <remote> <commit>:refs/heads/<branch>`), at an interval or once a day (optionally skipping weekends); commits keep their dates. A queued commit takes what is staged at scheduling time and commits it later on the same branch, without running hooks. Every item checks first that its branch is where it was when scheduled and never forces; a refused item stays in the Queue tab with the reason, and later drip-feed steps wait for it. Items run while the app is open (checked every 20 seconds); while it is closed and something is queued, a Windows scheduled task ("Git Manager queue") starts `git-manager --run-queue` every 5 minutes, which runs what is due without a window, shows a notification, and removes the task once the queue is empty
- Spread commit dates: gives the unpushed commits of a branch, from a chosen one to the tip, new author and commit dates inside a window (dates, weekdays, hours), in order and unevenly spaced, never before the commit they build on or in the future. Previewed as a table of old and new dates; rewritten in memory with `git commit-tree` (same files, authors and messages), undoable; pushed commits are not offered
- Undo for reshape, resplit, merge, new, renamed and deleted branches, move, copy, revert, reset, Commit all and spread dates: every ref the operation changed goes back, as long as nothing was committed on top since (a reset is undone with `reset --mixed`, so the work tree is left alone)
- Look: cool blue-gray toolbar and sidebar around white panes, one blue accent, an accent bar on the selected row; light, dark or follow the system (Settings, General); short transitions for hover, press, dialogs, menus and view switches, turned off when the system asks for reduced motion
- Settings (gear button at the right end of the toolbar, shown in place of the main panes; the button, Escape or a click outside closes it, and unsaved edits block closing until saved or discarded): General (theme, stale-branch age, what window focus reloads), Branches (default branch, naming rule, layout, per repository), IDE (default and per-repo choice, Test button), Accounts (the profiles), About (versions and storage paths); stored in `settings.json` in the app config dir, per-repo values keyed by repo path
- IDE choice: JetBrains IDEs (WebStorm, IntelliJ IDEA, PyCharm, RustRover, PhpStorm, GoLand, CLion, Rider), VS Code, Cursor, Zed and Sublime Text are detected with version and path, or a custom command; every "Open in" button names the chosen IDE, and double-clicking a diff line opens the file at that line

Resplit never touches the work tree: each commit is cherry-picked in memory with `git merge-tree --write-tree` and `git commit-tree` (original author, date and message), a commit already sitting on the new tip is reused, and the branches are created in one `git update-ref --stdin` transaction. Merging into a branch that is not checked out works the same way; on conflicts it asks to switch to that branch, where `git merge --no-ff` stops for the IDE and the operation bar. This needs git 2.40 or newer.

GitHub access reuses Git Credential Manager: the app asks for the pinned account's token with `git credential fill` (GCM shows its sign-in window the first time) and keeps it in memory only. After the first successful API call with a token, the app runs `git credential approve`, as git does after a push, so GCM keeps a token from a new sign-in. "Sign in again" in Settings, Accounts runs `git credential reject` and signs in anew. PRs and checks are loaded on repo switch, Fetch, Refresh, and on window focus at most every two minutes (can be turned off in Settings, General). `GIT_MANAGER_GITHUB_API` points the app at another API base (used by the tests).

Reshape runs `git rebase -i` with a todo written by the app (via `GIT_SEQUENCE_EDITOR`); messages are applied with `exec git commit --amend -F`, so git never opens an editor. State for in-progress operations and the undo log lives in `.git/git-manager/`.

Staging works on the real index, so it matches what the IDE and `git status` show. Line staging builds a patch from the displayed diff and applies it with `git apply --cached`; a selection made on an outdated diff is refused.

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

`npx -y pnpm@8.15.9 dev` alone serves the UI at http://localhost:1420. Outside Tauri it uses `src/dev/mock-ipc.ts`, which replays backend output recorded in `src/dev/fixture.json` (regenerate with the ignored `dump_ui_fixture` test). Staging and deleting only pretend to succeed there. The fixture predates line counts, so the mock adds made-up counts and commit diffs for the trees and the preview.

## Styling and icon

Colors are CSS variables in `src/style.css`: the light set on `:root`, the dark set on `:root[data-theme="dark"]`. `data-theme` is set before the first paint by a small script in `index.html` and kept in sync by `src/theme.ts`, which also colors the native title bar. The sidebar and toolbar map the general tokens to their own (`--sidebar-*`, `--toolbar-*`), so their surfaces can differ from the panes without touching components.

File type icons come from [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) (MIT, the `material-icon-theme` package). A small Vite plugin in `vite.config.ts` turns its manifest into a lookup by file name and extension (`virtual:file-icons`, loaded on first use) and serves the SVGs from `/file-icons/`, copying only the file icons (about 640, 1.6 MB) and the license into the build; `src/fileIcons.ts` matches names the way VS Code does and picks the light variants in the light theme.

The app icon's source is `app-icon.svg`; regenerate every size with `npx -y pnpm@8.15.9 tauri icon app-icon.svg` (then delete the `android` and `ios` folders it adds).

## Opening files in the IDE

Detection (`src-tauri/src/ide.rs`) looks in Program Files (and its `JetBrains` folder), `%LOCALAPPDATA%\Programs`, JetBrains Toolbox (`%LOCALAPPDATA%\JetBrains\Toolbox\apps` and its `scripts` folder) and PATH; on macOS in `/Applications` and `~/Applications`. The newest version of each product wins. Without a choice in Settings the app uses WebStorm if installed, else the first IDE found. `cargo test show_detected_ides -- --ignored --nocapture` prints what this machine has.

How a file at a line is opened:

| IDE | Arguments |
|---|---|
| JetBrains | `<repo> --line N <file>` |
| VS Code, Cursor | `<repo> -g <file>:N` |
| Zed, Sublime Text | `<repo> <file>:N` |
| Custom | the command with `{repo}`, `{file}`, `{line}` filled in; without a file, words containing `{file}` or `{line}` and a flag right before them are left out |

A launcher that exits with an error within two seconds is reported in the app.
