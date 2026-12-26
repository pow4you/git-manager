# How to use Git Manager

The screenshots show the browser build with demo data (`src/dev/mock-ipc.ts`); the desktop app looks the same. Numbers in the text match the numbered callouts. To take them again after a UI change, see [Updating the screenshots](#updating-the-screenshots).

- [The main window](#the-main-window)
- [Reading the graph](#reading-the-graph)
- [Switching branches](#switching-branches)
- [Search everything](#search-everything)
- [Searching the graph](#searching-the-graph)
- [Committing](#committing)
- [Reviewing the commits](#reviewing-the-commits)
- [Acting on a commit](#acting-on-a-commit)
- [Acting on a branch](#acting-on-a-branch)
- [Putting a branch's commits on new branches (resplit)](#putting-a-branchs-commits-on-new-branches-resplit)
- [Branch names, default branch and layouts](#branch-names-default-branch-and-layouts)
- [Working with a layout](#working-with-a-layout)
- [Scheduling pushes](#scheduling-pushes)
- [Releases and their files](#releases-and-their-files)
- [Undo, drag and drop](#undo-drag-and-drop)
- [Keyboard](#keyboard)

## The main window

![The main window with the History view](images/overview.png)

1. **Repository switcher.** Switch between repositories (type to search, star your favourites to keep them on top; the others are sorted by last change), add one that is on your computer (**Add existing**: type or paste its path or pick it with Browse; or drop its folder onto the window), create a new repository or clone one. Next to it, **Current branch** opens the [branch picker](#switching-branches) (Ctrl+B).
2. **Views.** Changes shows uncommitted work (the badge counts changed files), History shows the graph, Queue shows scheduled commits and pushes.
3. **Branch sidebar.** Local and remote branches, then pull requests, pipelines, worktrees, stashes and more. The rest opens by itself while there is room; click a header to open or fold a section for good, and choose "Arrange automatically" in the "..." menu to undo that. Names with a slash are grouped into folders, as in WebStorm: `feat/search` shows as `search` in the folder `feat`; click a folder to fold it. A branch in the same folder as the branch it sits under shows without the folder. Branches show commits to push (↑) and pull (↓) and `merged` and `stale` badges. Right-click a branch, or use its `...` button, for the [branch menu](#acting-on-a-branch).
   - **Favourites** come first, with a filled star. The default branches (the repository's default branch, `origin/HEAD`, and `main`, `master` and `develop`) start as favourites. Hover any branch and click its star to add or remove it, or use Organise › Add to favourites in its menu. Favourites are kept per repository.
   - **Sort** (the button next to "+" in the Local header): Recently used (the branches you checked out last, then by last commit; the default), Recently committed, or By name. A folder sits where its first branch would. The branch picker uses the same order.
4. **Pull request and checks.** The PR number opens the pull request; the dot is the CI state (green passed, amber running, red failed) and opens the run.
5. **Uncommitted changes.** A row on top of the graph on the checked-out branch's lane. Select it to see the changed files; "Open Changes" goes to the Changes view.
6. **A commit.** Click to see its details, right-click for the [commit menu](#acting-on-a-commit).
7. **Commit detail.** Author, date, parent and the changed files. Click a file to show its diff under the graph (pictures, sounds, videos and PDFs show before and after; documents have a switch between Lines and Preview); Up and Down move between files, Escape closes it. "Open in WebStorm" (or your IDE) is on every text file. A binary file has **Open in application** instead, which uses the program your system has for it; a type that could start a program is shown in its folder instead. Right-click the button for the other ways to open the file.
8. **Toolbar.** The field in the middle [searches everything](#search-everything). Sync (fetch every remote, reload, update pull requests and checks); Pull and Push with the number of commits; Undo after an undoable operation; Reshape the current branch; open the repository in your IDE. You rarely need Sync: the app watches the repository for changes from your IDE or a terminal, checks the remotes for new commits when you come back to the window and every minute, and fetches every remote every 10 minutes (Settings, General).
9. **Settings.** Theme, row height, accessibility (text size, high contrast, colours for each kind of colour blindness, shapes in the graph, sounds), IDE, accounts and the branch rules per repository. If you like Git Manager, "Support Git Manager" at the end of General adds a line about it to your pull requests and releases, or to your commits; both are off until you turn them on.

## Reading the graph

![The graph with branch bubbles, a stash row and a folded merge](images/graph.png)

The graph follows Fork: thin lines that turn at right angles with a rounded corner, a small dot for a commit and a ring for a merge, in the colours of the Vienna metro lines. The default branch always keeps the first column (red). Each message starts right after the lanes of its own row.

1. **Branch bubbles.** A branch's name sits before the message, outlined in its lane's colour. The checked-out branch has a check and bold text. Double-click a bubble to check the branch out; right-click it for the [branch menu](#acting-on-a-branch). Hover a bubble, or a branch in the sidebar, to dim everything that is not on that branch.
2. **Remote at the same commit.** When the remote branch is where the local one is, it is not a second label but a small mark in front (GitHub's logo for the GitHub remote).
3. **Remote-only branch.** A branch that exists only on the remote is a bubble with the mark inside; double-click it to check it out as a local branch.
4. **Stash.** Each stash is a row above the commit it was made on, with a box and a dotted line down to that commit, and the branch it was made on. Select it to see its files and diff, right-click for Apply, Pop, Delete and Copy. Clicking a stash in the sidebar selects its row.
5. **Folded merge.** The chevron on a merge folds away the commits that came in through it; the row then shows how many (+2), and the branch labels from inside move onto it, greyed. With a merge selected, ← folds it and → unfolds it. Shift+← and Shift+→ go to the commits of the lane next to it. Right-click the column titles for Fold all merges and Unfold all merges. Folded merges are kept per repository.
6. **Longer message.** ↩ after the subject means the message has more lines; they show in the commit detail.
7. **Another worktree.** A worktree of this repository with uncommitted changes is a dashed row above the commit it has checked out: its folder name and how many changes. Select it to see the files, double-click it to open it in this window.
8. **Columns.** Author (with the GitHub picture), short commit id, and date and time in your system's format (hover it for how long ago). Drag a column title's left edge to make it wider or narrower; the widths are kept.

To see less, right-click a branch and choose **Organise › Hide from the graph**. The bar above the graph says how many branches are hidden: click it to pick one to show again, or "Show again" for all of them. A crossed-out eye in the sidebar marks a hidden branch and shows it again too.

**Only this branch** (the button next to "Message") keeps the checked-out branch, what it was made from and the default branch. The commits then say where they stand: an arrow means not pushed yet, *landed* means the change is on the default branch, *rewritten* means a newer version of the commit is on the remote. Hover a mark to see which commit that is.

Pictures come from GitHub: `...@users.noreply.github.com` addresses need no request; other addresses are looked up once per repository for the commits in view, while you are signed in to GitHub for it. Settings > General turns pictures off (initials only) and can hide stash rows from the graph.

## Switching branches

![The branch picker](images/branch-picker.png)

Click **Current branch** in the toolbar, or press Ctrl+B anywhere.

1. **Search.** Type to filter actions and branches together. Letters do not have to be next to each other: `fsrc` finds `feat/src`. While you type, each group is one list with the best match first, the folder part of a name muted and the matched letters bold; favourites and recently used branches win close calls. Four or more hex digits also offer "Check out commit ...".
2. **Actions:** Sync, Pull, Push, Commit... (goes to Changes with the cursor in the summary) and New branch....
3. **Groups:** Recent (the checked-out branch and the last ones you checked out), Local, one per remote, and Tags. Click a header to fold it; Tags starts folded.
4. **Star.** Favourites show a filled star; hover any branch and click to add or remove it.
5. **Commits to push (↑) and pull (↓)**, and the branch's upstream.
6. **›** opens the [branch menu](#acting-on-a-branch) for that branch.
7. **Gear:** Group by folder, Show recent branches, Show tags.

Up and Down move, Enter switches to the branch (a remote branch becomes a local branch that tracks it), → opens the branch menu (or a folder), ← folds a folder, Escape closes. A tag is checked out without a branch, after asking.

## Search everything

![Search everything](images/search.png)

Click **Search** in the toolbar, or press Ctrl+P (Command+P on a Mac).

1. **One field** for everything in the repository.
2. **Results in groups:** actions, branches, tags, stashes, commits, files, repositories and Settings sections. Each group shows its best 5; "N more" shows the rest.
3. **Matched letters** are bold, as in the branch picker.
4. **Commits** match on message, author or the start of a SHA. Git is asked 150 ms after you stop typing.
5. **SHA, author and age** of each commit.
6. **Files** in the checked-out commit.

With nothing typed you see everything the app can do, under headings: your recent picks, then Everyday, Commits, Stack, Create, the checked-out branch, Repository, View, App and Settings. An action that cannot run right now is grey and says why. Actions are also found by other words people use for them: "squash" finds Reshape, "restore" finds Bring back deleted work. What you picked before ranks first. Picking does what you would expect: an action runs, a branch is switched to, a tag is checked out after asking, a stash opens its menu, a commit is selected in History, a file opens in your IDE, a repository opens, a Settings section opens.

## Searching the graph

![Graph search](images/graph-search.png)

Press Ctrl+F (it switches to History).

1. **Search** commit messages, authors and SHAs. A word like `path:src/search.ts` limits the search to that path, counted from the repository root; `path:` alone lists every commit that touched it.
2. **Where you are**, "2 of 4".
3. **Previous and next match** (Shift+Enter and Enter). Each match is selected and scrolled into view.
4. **In changes** also finds commits whose changes add or remove a line with the text (`git log -G`). Slower, so it is off by default.
5. **A match**, in bold.
6. **Everything else** is dimmed while the search is open.

When some matches are older than the loaded history, the bar shows "N older": click it to load more history (four times as much) and go on to the first of them. The "Older history not shown" row at the end of the graph loads more the same way. Escape closes the search.

## Committing

![The Changes view](images/changes.png)

1. **Changed files.** Tick a file or a folder to stage it; the numbers are lines added and removed, the letter is the status. **Suggest stage** above the list stages only the changes that belong in the next commit (the first commit the split button would make, down to single lines) in place of what is staged. Commit it, then click again for the next one.
2. **The split button** (below Commit, after "or") says what it would do, for example "Commit as 3 commits on 2 branches..."; hover it for why. It cuts the changes (what is staged, or every uncommitted change when nothing is) into blocks, groups them into commits that each build on the ones before, gives each commit the branch it belongs on (see [Parent branches](#parent-branches-epics-features-and-deeper)), and opens [the review](#reviewing-the-commits). Nothing is written until you confirm.
3. **Hunk checkbox.** Stages or unstages the whole hunk.
4. **Line checkbox.** Click a line, or drag over several, to stage only those lines.
5. **Summary and Suggest.** The summary is optional everywhere: without one, Commit, Later and the review write it from the changes. A description you typed stays below it. Suggest reads the staged diff and writes a summary and a description ("Add highlightMatch to search.ts"). It only fills fields that are empty or still hold its last suggestion.
6. **Commit** commits what is staged, as you selected it, as one commit with `git commit` (hooks included). Only its branch is picked: when it belongs on another branch (a child it builds on, or a new branch off a protected or busy branch), the button names it, and that branch is checked out afterwards. **Later** commits what is staged now at a time you choose (see [Queue](#scheduling-pushes)).

**Absorb into earlier commits** is the magnet next to the split button; it works once something is staged. It is for fixes to work that is already committed on this branch: each staged change goes into the commit it belongs to. The dialog lists the commits, newest first, with the changes under them and why they are there; drag a change to another commit, or use **Move to**, also to leave it staged. When a commit would conflict, the dialog names it and waits until the change is moved. Pushed commits, merges and commits by others are left alone until you tick the box for them. One Undo brings back the commits and what was staged.

## Reviewing the commits

![Review the commits](images/review.png)

1. **Left uncommitted.** Blocks with nothing tying them to another change start here, with the reason. The column stays pinned on the left while you scroll.
2. **One lane per branch.** The checked-out branch comes first, then existing branches and new ones. A lane shows where a new branch starts, its parent, and why the commits go there. Edit a new branch's name in place; **Move to main** puts the lane's commits back on the checked-out branch.
3. **A block.** One function, method, CSS rule or top-level key, shown as diff lines. Drag a block by its header, or click lines (Shift for a range) and drag only those. Each commit's message is suggested from its blocks; edit it at the top of the column. Clear the summary and it is written again when you confirm.
4. **Why it is here**, for example "Adds helper, used in search.ts". A wrong link is easy to spot and undo.
5. **Branch of a commit.** Move a commit to another lane, or to a new branch named after it.
6. **Confirm** writes every commit and branch at once. One Undo takes it all back: the changes are uncommitted again and the new branches are gone.

Below the lanes:

- **Merge ... back into main.** Ticked, the new branches are merged into the checked-out branch with merge commits and your files stay as they are. Unticked, the changes on other branches leave your files and live only on those branches; a file that also keeps uncommitted lines is refused. When every commit goes to one other branch, that branch is checked out afterwards with the changes.
- **Everything on main** turns branching off for this commit.
- **Stagger dates** spreads the author and commit dates over a window of dates, weekdays and hours, as Spread commit dates does, never before the current commit or in the future. Each commit shows its date.
- A block that uses a name its commit will not have (added later, left uncommitted, or on another branch) is marked, and Confirm waits until it is moved; **Reorder commits** fixes the order, **Confirm anyway** writes it as it is.
- **Later** queues the commits and branches as they are on the sheet for a time you choose (see [Queue](#scheduling-pushes)). When some of them leave your files for another branch, do not edit those files or stage anything until then; otherwise the item stops with the reason and nothing is changed.

While a commit is split during Reshape, every commit stays on the branch being reshaped.

## Acting on a commit

![The commit menu](images/commit-menu.png)

1. **Commit menu.** Right-click a commit. Every item has an icon; hover it for what it does in plain words and the git command it runs. Greyed-out items say why they are unavailable.
2. **Check out ›** lists the branches at this commit and the commit itself, without a branch.
3. **New from here ›** starts a branch, a tag or a worktree at this commit. A branch name is suggested from its message.
4. **Edit ›**: reword it, squash it into the one before, reshape from here, or drop it.
5. **To another branch**: **Copy** puts it on another branch too, in memory when that branch is not checked out. **Move** also takes it off the current branch, which works only for commits the default branch does not have yet.
6. **Chips.** Some items come in variants, shown on the right. Clicking the item runs the highlighted one, clicking a chip runs that one. For Pull, Reset and To another branch it is then the default for next time (kept per repository). Reset: **Soft** keeps the later commits' changes staged, **Mixed** brings them back as uncommitted changes, **Hard** throws them away (only when nothing is uncommitted; Undo brings them back).
7. **Copy ›**: the short or full id, the message, or the link.
8. **Look into it › Run a command here** tests or builds the commit in a folder of its own, so your files stay as they are. Type the command as in a terminal, with the installation the first time (`npm ci && npm test`); the folder keeps what is installed. With `{test}` in the command it runs once for each test file (`node --test --experimental-test-coverage --test-reporter=lcov --test-reporter-destination=lcov.info {test}`), and the review then keeps a changed test with the code it runs.

Every menu has the same order: what you do most, then submenus, then Copy, and Delete last. In the menu, Up and Down move between items, Left and Right between chips, Right opens a submenu and Left closes it, Enter runs, Escape closes.

## Reshaping a branch

**Reshape** in the toolbar opens the commits of the branch you are on, newest first like History. **Reshape from here** on a commit opens the same board with everything from that commit on.

- **Reword:** click a message, or the pencil.
- **Squash** puts a commit into the one below it; you can edit the combined message.
- **Split** stops at the commit so that you can commit its changes in parts.
- **Drop** removes a commit. Press any of these again to take it back.
- **Move** a commit by dragging its row, or with the arrows.
- **Show earlier commits** goes further back, up to the nearest merge. A cloud marks commits that are already pushed.

Nothing changes until **Apply**, and Undo takes it back. Uncommitted changes are only asked about then. When a commit cannot be reshaped where you are, for example because it came in with a merged pull request, the board says why and offers the branches where it can.

## Acting on a branch

![The branch menu](images/branch-menu.png)

A branch has this one menu wherever you click it: the sidebar, the branch button and its picker, or its label in the graph. A branch and its copy on the remote share it too.

1. **Switch to**: when the branch has news on the remote, **Pull first** is chosen. It updates the branch before switching to it, so your files change only once, for example when going back to `main` after a merged pull request. **Only switch** leaves it as it is.
2. **Push to origin**: **Now**, **Later** at a set time, or **One by one**, spread over days. See [Scheduling pushes](#scheduling-pushes).
3. **Merge ›** merges with a merge commit. The dialog first shows the incoming commits and which files would conflict.
4. **Commits ›** changes or divides the branch's commits; **Split into new branches** opens the [resplit board](#putting-a-branchs-commits-on-new-branches-resplit).
5. **Delete**: **Local**, **Remote** or **Both**. A chip that does not apply is greyed with the reason (Local on the checked-out branch, Remote on a branch without one). Deleting on the remote asks first and cannot be undone here.

**Pull without switching** updates a branch and leaves you where you are. New from here › starts a branch, a child branch or a worktree; Organise › holds Rename, the parent branch, favourites and Hide from the graph. The items are also in [search everything](#search-everything) for the checked-out branch ("Pull: Rebase").

The buttons at the top have a menu too: right-click Pull or Push for each way of doing it, Sync for how often to fetch, or the gear for the theme.

## Putting a branch's commits on new branches (resplit)

![The resplit board](images/resplit.png)

1. **Base.** Where the new branches start; by default the default branch.
2. **Left out.** Commits dropped here go on none of the new branches.
3. **Branch name**, from the [naming rule](#branch-names-default-branch-and-layouts). Each column becomes one branch.
4. **Check per branch.** "Applies cleanly", or which commit needs a commit from another column.
5. **Add branch, Suggest branches, One branch per commit.** The board opens with every commit in Left out. Add a branch and drag commits onto it, or click "Suggest branches": a commit that uses or edits what another one added goes on its branch. "One branch per commit" gives each its own.
6. **After creating:** delete the source branch, or merge each new branch into main with a merge commit. On a protected branch, "Move the commits off" takes the place of Delete.
7. **Create.** Works in memory without touching your files, and is one undoable step.

## Parent branches (epics, features and deeper)

Any local branch can sit under a parent branch, to any depth: an epic with a feature branch per story, and branches under those. The sidebar shows children indented under their parent, like folders; the arrow folds a parent away. The parent is stored in the repository's git config (`branch.<name>.gm-parent`), so renaming a branch keeps it.

1. **Make the structure.** "New child branch..." on a branch, the Parent field in New branch, or "Put under a parent branch..." for one that exists. No commits move.
2. **Commit.** Commit and the split button work out which branch each commit belongs on. A change builds on a commit when it uses a name the commit adds, edits what it changed, or touches the lines next to its edits. Names come from the code's syntax tree, so a name in a string or a comment links nothing.
   - It builds on an open child branch (or a sibling under the same parent): it goes there.
   - It builds on the branch's own commits (since its parent, or since the default branch; on the default branch, the unpushed ones): it stays.
   - It builds on nothing, and the branch has no commits or children yet: it stays, as the branch's first story.
   - Otherwise it starts a new branch named from the summary: under the branch if it has children (an epic), next to it under the same parent if it is a feature with work of its own, or from the default branch.

   Commits that build on each other go to the same branch. When a commit goes elsewhere, the Commit button names the branch and the review shows each lane with its reason; "Everything on <branch>" in the review keeps it where you are, and "Commit here directly" in a branch's menu turns branching off for that branch. It decides by code, not by meaning: a docs or config change shares no names, so it counts as building on nothing.
3. **Several stories at once.** Unrelated changes on an epic each get a new branch under it in the same review.
4. **Finish a feature.** Merge › in its menu lists the parent first. Once the parent has all of it, it shows as merged.
5. **Commits already on the epic.** "Turn its commits into child branches..." opens the resplit board with "Make them child branches of <epic>" chosen; it switches on once every commit is on a branch. Each column becomes a child, and the epic is rebuilt as one merge commit per child, with exactly the same files. Refused for pushed commits.

## Branch names, default branch and layouts

Settings, Branches. Everything here is per repository; layouts are off until you choose one.

![Settings, Branches](images/layout-settings.png)

1. **Default branch.** "Detect" tries `origin/HEAD`, GitHub's default branch, `init.defaultBranch`, then `main`, `master`, `trunk` and `develop`. The line below says which rule decided. It drives merged badges, Clean, resplit and merge messages.
2. **Naming pattern** for every branch name the app suggests. `{type}` becomes feat, fix, docs, test, refactor or chore, read from the commit message; `{name}` is the message without its verb. Add a prefix (`lea/{name}`) or leave out `{type}`.
3. **Examples** update as you type.
4. **Layout.** Simple (an integration branch plus feature branches), Environments (integration, `testing`, `deploy/prod`), Time-boxed (day, week or sprint branches) or Custom.
5. **Period** of a time-boxed layout: `day/2026-12-09`, `week/2026-W50` or `sprint/3`.
6. **Protected branches** under this layout.

## Working with a layout

![The sidebar and commit box with a time-boxed layout](images/layout-at-work.png)

1. **Banner.** A protected branch has local commits its remote does not have. "Move to branches" opens the resplit board with those commits. "Move the commits off main" switches on once every commit is on a branch. Dismiss hides it until the branch moves.
2. **Lock.** The branch is protected. The sidebar is grouped by role: Production, Testing, Integration, Work, Features.
3. **Start today's branch** creates the current period's branch from the integration branch and switches to it.
4. **Close** appears on a period branch whose period is over and that is not merged yet. It merges the branch into the integration branch with a merge commit, then starts the current period's branch. Nothing happens on its own.
5. **"2 changes"**: this branch's commits fall into two independent groups. Click to open the resplit board with them sorted into branches.
6. **Commit** never commits on a protected branch: the work goes to a new branch named from the summary, from where the layout starts new branches (or from the protected branch when it builds on commits only that branch has). The protected branch does not move. "Everything on main" in the review commits directly.

In an Environments layout, Promote merges the integration branch into testing and testing into production, each with a merge commit. New feature branches start from the current period branch, or from the integration branch.

## Working with a stack of branches

A stack is a branch with other branches on top: make one with **New child branch**, or **Put under a parent branch**.

1. **The mark at a branch** says how it would come out of a rebase onto the default branch, as of the last fetch: an arrow when it updates cleanly, a warning with the files when it would conflict, a pause when a branch below it conflicts. Click it to sync.
2. **Sync its stack** shows what happens to each branch before anything moves. Landed branches go to the Archive unless you untick them. A branch that conflicts stays as it is, with the branches on top of it: rebase it by hand, then sync again.
3. **Check its stack** runs your test or build command on every commit. The marks in the graph show how it went. Commits that ran before are not run again; exit code 125 skips a commit.
4. **Stacked pull requests** opens one request per branch, each into the branch below.

**Look into it › Find the first bad commit since** in the commit menu starts a search from a commit that still worked. Let a command decide, or mark each commit yourself: **Open its files** puts it in a folder of its own to try it. You can close the dialog in between; the marks are kept until the app closes.

## Scheduling pushes

![Drip-feed push](images/drip-feed.png)

1. **Start** of the first push.
2. **Interval** between pushes, or **once a day** at a fixed time, optionally skipping weekends.
3. **Preview** of when each commit is pushed. Commits keep their dates.
4. **Queue** adds the pushes to the Queue view.

Queued items run while the app is open. While it is closed, a Windows scheduled task runs them every 5 minutes and removes itself when the queue is empty. Each push checks first that the branch is where it was when scheduled and never forces; a refused push stays in the Queue view with the reason.

## Releases and their files

The usual way to get build files onto a release is a workflow in the repository (GitHub Actions, GitLab CI) that builds when a tag is pushed and attaches its files. Git Manager shows how that went, and can attach files built on this computer when there is no such workflow.

![Releases with their files and builds](images/releases.png)

1. **Draft**: only people who can push see it. New release (the + on Releases) saves a GitHub release as a draft. When its tag is only on this computer, the draft is saved first and the tag pushed right after, so a release workflow the push starts finds the draft instead of making a second release.
2. **Build**: the state of the newest run its tag started, a turning ring while it runs. The tooltip lists the runs; a click opens the newest. Shown for drafts and the newest release.
3. **Files** of a release, with their size; the tooltip says how often each was downloaded. Double-click downloads one in the browser; right-click copies its link or, on a draft, deletes it.
4. **Fold** a release open to its files. Folded, the number says how many it has.

![Attaching files to a draft](images/attach-files.png)

Attach files... in a draft's menu (or Files in New release) sends files from this computer:

1. **Files** picked with Add files... or dropped on the window; × takes one off the list.
2. **Older than the tag**: the file was last changed before the tag's commit, so it may be an old build.
3. **SHA256SUMS** adds a checksum file listing the files, so people can check their download.
4. **Warnings** when the checked-out commit is not the tag's or there are uncommitted changes: files built here may not match the tag.
5. **Attach** uploads them one after the other with their progress; Stop ends it, and files already sent stay on the draft. A file with the name of one already on the release replaces it.

![Publishing a draft](images/publish-release.png)

Publish... in a draft's menu asks first and lists the files it has (1). It warns (2) while its tag's build still runs, when that build failed, or when it has no files. Some repositories make published releases immutable, so check the files before publishing.

"Edit title and notes" in the menu of any release changes what it says. On a published release everyone sees the change once you save.

GitLab has no drafts: a release is public as soon as it is made. Its files are picked in New release; they go to the project's package registry first, then the release is made with links to them, so it is never public without its files. To add files to a GitLab release later, use GitLab.

## Undo, drag and drop

- **Undo** (toolbar) reverts the last operation that changed branches: reshape, resplit, absorb, merge, move, copy, revert, reset, new, renamed or deleted branches, Commit (all its commits and branches at once), spread dates, discarded changes and "Restore everything" from the timeline. It works as long as nothing was committed on top since.
- **Timeline** (right-click Undo or Redo, the clock on the Archive section in the sidebar, or search for "Timeline"). **Every moment** lists what the repository was like after each operation, also after work in a terminal or an IDE. Choose the moment before something went wrong: **Restore** on a branch brings back only that one, **Bring back files** applies the uncommitted changes of then, and **Restore everything** goes back to all of it. What is there now is on the timeline first, and Undo takes it back. Files that git does not track are only kept after you tick "Also keep untracked files in this repository".
- **Versions of this change** (right-click a commit, or click the change ID in its details). Amending or reshaping a commit makes a new version of the same change; the older ones are listed here. Choose one to see what is different: **Restore version** puts all of it back in its place, **Restore** next to a file only that file. "two versions" on a commit in the graph means that another branch has a version of the same change that went a different way; **Side by side** shows both, and **Use this one** takes the other.
- **What can come back** (the timeline's second tab): deleted branches, dropped stashes and lost commits, newest first. A stash or branch comes back as it was; a lost commit gets a new branch. How long things are kept is in Settings, General, Clean up.
- **Conflicts you resolved before.** When the same conflict comes up again, it is resolved the same way. The bar at the top names each file and when its resolution was recorded: check it, tick it in Changes and Continue. **Undo** next to a file brings its conflict back and forgets that resolution. **Recorded resolutions** (also in the search) lists them all, with what each one changed, and deletes them. Git in a terminal uses the recordings in that repository too.
- **Drag a branch** (sidebar row or graph label) onto a local branch to merge it.
- **Drag a commit** onto a branch for Move here and Copy here, or onto another commit of the checked-out branch to reorder (opens Reshape).
- **Drop a folder** from Explorer onto the window to add it as a repository.
- Escape cancels a drag, closes a dialog or the file preview. After a button that took you to another view (Settings › Help and logs › the Git log, a commit from the search) it takes you back.
- **Text you typed in a dialog stays** when you close it, also after a restart: pull request, release, merge, Reshape, the split sheet, feedback, stash and tag. Open the dialog for the same thing again and the text is back, with **Start over** to drop it.

## Keyboard

- **Ctrl+B** opens the [branch picker](#switching-branches).
- **Ctrl+P** opens [search everything](#search-everything).
- **Ctrl+F** opens [graph search](#searching-the-graph).
- **Ctrl+Shift+F** syncs, **Ctrl+T** pulls, **Ctrl+Shift+K** pushes, **Ctrl+K** starts a commit (as in WebStorm).
- **Ctrl+Shift+S** stashes, **Ctrl+Shift+B** creates a branch, **Ctrl+Shift+O** opens the repository in your IDE.
- **Ctrl+0** selects HEAD in History; **Ctrl+1**, **Ctrl+2** and **Ctrl+3** show Changes, History and Queue; **Ctrl+J** shows or hides the detail pane.
- **Ctrl+L** opens the [git log](#git-log).
- In the graph, **Up** and **Down** move the selection; on a merge, **Left** folds it and **Right** unfolds it.
- In a menu, **Up** and **Down** move between items, **Left** and **Right** between chips and into or out of a submenu.

On a Mac, Cmd takes the place of Ctrl. These work in text fields too. Settings > Shortcuts lists them all.

## Git log

Ctrl+L, or "Show the git log" in search everything, shows every git command the app ran since it started, newest first: when, how long, how it ended and the command. Click a row for what git wrote. Passwords and tokens in URLs are masked. Filters keep it to the open repository (the default), hide commands that only read, or match text. When an action fails, the error bar has **Show in git log**, which opens the log on the command that failed. **Open log folder** opens the log files, which keep earlier sessions too; attach them to a bug report.

## Conflicts are checked first

Before move, copy, revert and Reshape change anything, the app runs their steps in memory with `git merge-tree` and says where they would stop on a conflict. The branch list in Move and Copy marks branches with "(conflicts)" and lists the files; Revert lists them in its confirmation; Reshape marks the step it will stop on. A copy onto the checked-out branch, a revert and a reshape still run and stop for you to resolve in your IDE; a move, or a copy onto a branch that is not checked out, is refused up front, with a note on where to do it instead.

## Updating the screenshots

```
pnpm dev
node scripts/doc-screenshots.mjs
```

The script drives the installed Microsoft Edge headless against the dev server and writes `docs/images/*.png` at 2x. Pass scene names (`overview`, `graph`, `changes`, `review`, `commit-menu`, `branch-menu`, `resplit`, `layout-settings`, `layout-at-work`, `branch-picker`, `search`, `graph-search`, `drip-feed`, `releases`, `attach-files`, `publish-release`) to take only those. The release scenes load the demo data with `?release-files`, where the draft v0.4.0 already has files. `EDGE` points it at another Chromium browser.
