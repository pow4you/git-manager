# Git manager: plan

Status (2026-12-11): M19 (UI overhaul) started on the branch `M19`. The UI before it is kept on `legacy/ui-v1` (at `3524079`). M18 is merged into main.

Status (2026-12-10): M18 is built on the branch `M18` (not merged). One engine (`src-tauri/src/commit_plan/`) behind the Commit and Suggest split buttons replaces the M15 splitter and the M16 auto brancher; the old code is kept on `legacy/splitter-v1` (at `b5848d5`).

Status (2026-12-09): M1 to M5 are done. The roadmap M6 to M15 below was approved on 2026-12-09, after being regrouped into three phases with Settings and the IDE choice added as M6. M6 is built except the shakedown on real repositories (step 3), which needs the real app on this machine. M7 is built: the Slate direction was chosen from three mockups (Slate, Ink, Sand), and the name stays "Git Manager".

## Problem

GitHub Desktop has the right feel (calm, few controls, plain-language actions) but no branch graph, no way to split or reshape commits, and it is tied to one GitHub account. Fork and GitKraken have the history tools but cost money and bury them in a busy UI; Gitnuro and Ungit look cluttered and still miss the operations. The goal is a small cross-platform app for branch and history work, with GitHub Desktop's simplicity, that hands diffs and conflicts to WebStorm.

## Decisions

- Stack: Tauri 2 with a Vue 3 + TypeScript UI, and a Rust backend that calls the git CLI (details under "Stack" in the appendix).
- GitHub auth: HTTPS through Git Credential Manager. Each repo is pinned to an account with `credential.https://github.com.username`; the API token is read with `git credential fill` and kept in memory only. No keychain storage, no OAuth app (decided 2026-12-09).
- Diffs are shown read-only in the app; editing and conflict resolution happen in your IDE (WebStorm by default, selectable globally and per repo from M6).
- Every operation that moves or deletes refs goes through the undo log (one click back, as long as nothing was committed on top since).
- Plain-language labels ("Update from main", "Merge into main", "Delete merged branches"), with the git command shown on hover.

## Roadmap

| # | Milestone | Status | Needs |
|---|---|---|---|
| M1 | Read-only graph, branch cleanup | done `aed84ec` | |
| M2 | Changes view with hunk and line staging | done `2cae49d` | |
| M3 | Reshape and split, with undo | done `5b117fa` | |
| M4 | Resplit board, merge with merge commit | done `bccc646` | |
| M5 | Account profiles, PR and CI status, push, create PR | done `7a7dd65` | |
| **Phase 1: daily driver** | | | |
| M6 | Settings, IDE choice, shakedown | built, shakedown pending | |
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
| M17 | Local model for commit messages | planned | M18 |
| **Phase 5: one commit button** | | | |
| M18 | Commit splits and branches in one step | merged | M16 |
| **Phase 6: UI overhaul** | | | |
| M19 | Components, Pinia stores, strings in i18n | in progress on `M19` | M18 |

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
|        | @@ -10,6 +10,8 @@         | README  binary  |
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
- Anything with its own handler or derived state (computed disabled, tooltip, store call) is a component. Pure layout stays markup.
- No user-facing string literals in `.vue` or `.ts`. Git commands shown on hover stay literal.

Stores (`src/stores/`, setup style): `repos`, `repo`, `github`, `settings`, `history`, `changes`, `operations`, `queue`, `ui`, `dialogs` (one typed request in place of the dialog flags; `confirm()` returns a promise), `notices`. A `usePersisted` helper replaces the scattered localStorage calls.

Folders (`src/components/`): `ui/`, `app/`, `toolbar/`, `banners/`, `sidebar/`, `history/`, `changes/`, `diff/`, `queue/`, `settings/`, `dialogs/` (one subfolder per dialog, the large ones split up), and `src/menus/` reading the stores.

i18n: `vue-i18n` (composition mode), English only for now, `src/locales/en/<namespace>.json` per folder, type-checked keys, vue-i18n plurals. Strings move with their component, so each file is touched once. Messages that come back from the Rust side stay English for now (follow-up: codes and parameters).

#### Order of work, on branch `M19`

Each step leaves the app working; checked with `pnpm build`, the dev preview on mock IPC and `scripts/doc-screenshots.mjs` (class names used there stay).

1. Foundations: Pinia, vue-i18n, `usePersisted`; `settings`, `notices`, `repos`, `repo` stores; App.vue reads from them.
2. `dialogs` store and `DialogHost`; dialogs move one at a time; confirm becomes `await dialogs.confirm()`.
3. `operations` store (run, stash offer, sync, merge, periods); menus to `src/menus/` on the stores.
4. App shell: toolbar and its buttons, banners, welcome.
5. Sidebar.
6. History and the `history` store.
7. Changes and diff, `changes` store (drafts; no `defineExpose`).
8. Settings and queue.
9. Large dialogs: review sheet, resplit, reshape.
10. Last pass: no raw strings left, old files deleted, docs and screenshots if anything visible changed.

## Not scheduled

- Installer builds (`tauri build`) and first checks on macOS and Linux.

## Out of scope

- Side-by-side or word-level diffs, diff settings, blame. Use the IDE.
- Merge-conflict editing. On conflict the app pauses the operation, lists conflicted files with "Open in <IDE>", and offers Continue / Abort.
- Editing in diffs. The commit preview (M8) is read-only.
- File history, submodules, LFS, worktrees, tags beyond display.
- Hosts other than GitHub. The git side works with any remote; only the GitHub layer is GitHub-specific.

## Open questions

- None open. The app name stays "Git Manager" (decided 2026-12-09); the icon is a small transit map: three lines leave one station and split off to their own terminals, as resplit does with a branch.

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

### Stack

**Tauri 2 + Vue 3/TypeScript UI, Rust backend that calls the git CLI.**

- Tauri: small installers (around 10 MB against roughly 100 MB+ for Electron), low memory, one codebase for Windows, macOS and Linux. Vue matches the existing Nuxt/Vue work. Rust handles process management, parsing and graph layout.
- git CLI rather than libgit2: rebase, cherry-pick, merge and push behave exactly as in WebStorm and the terminal, including hooks, `.gitconfig`, Git Credential Manager (which already supports several GitHub accounts per host) and SSH config. libgit2 has no interactive rebase and weaker credential and hook support, so the hardest features would have to be reimplemented. Reads that turn out slow on large repos (graph, status) can later move to `gix` (gitoxide) without changing the UI.
- Syntax highlighting with Shiki in the UI. GitHub API via the REST endpoints, with tokens from Git Credential Manager. The keychain and OAuth device flow first sketched here were replaced by the GCM decision.

Alternative considered: **Electron + Vue/TypeScript, Node backend with the git CLI** (via `simple-git` or plain `child_process`).

- For: TypeScript end to end, Chromium renders identically on all three platforms, larger ecosystem of examples.
- Against: much larger app and memory footprint; a second process model to secure.
- Tauri's main cost: it uses the system webview (WebView2, WebKit on macOS, WebKitGTK on Linux), so CSS and performance can differ per platform, and Linux WebKitGTK is the weakest of the three. For an app with simple UI this is acceptable; the graph view needs testing on Linux early.
