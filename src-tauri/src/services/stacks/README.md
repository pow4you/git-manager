# Stacks

Branches on top of each other, as the parents in git config set them. A stack starts from the default branch or another protected one.

| File | What it does |
|---|---|
| `mod.rs` | Reads the stacks: their branches, each one's own commits, and the branch they start from. |
| `trial.rs` | The trial rebase after a look at the repository: how each branch would come out. In memory. |
| `sync.rs` | Syncs a stack: a preview, then what it showed. |
| `requests.rs` | A pull or merge request per branch, each into the branch below. |

**The trial** replays the next commit of every branch in one `git merge-tree --stdin`, so its git calls follow the longest stack, not the number of branches. Answers are remembered until a branch of the stack or its base moves. At most 300 branches, the newest, and 60 commits per branch.

**A sync** writes the rebased commits in memory and lands them with the commit engine's executor: one ref transaction, one undo entry. `basis` names the state the preview saw; when something moved since, nothing is done. It never pushes without a lease on the commit the app has seen, and leaves alone a branch whose remote one has commits the local one never had.

Whether a change has landed: the trial compares patch ids and who made a commit when, for all branches together; a sync asks `same_changes` in `services/history/marks.rs`, which is exact.

Its commands are in `commands/stacks.rs`, the frontend's side is `src/viewmodels/stacks.ts`.
