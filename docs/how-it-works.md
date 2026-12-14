# How it works

Notes on what the app does under the hood for the operations that move refs, talk to GitHub or touch the index. From the original README.

## Resplit and merging in memory

Resplit never touches the work tree: each commit is cherry-picked in memory with `git merge-tree --write-tree` and `git commit-tree` (original author, date and message), a commit already sitting on the new tip is reused, and the branches are created in one `git update-ref --stdin` transaction. Merging into a branch that is not checked out works the same way; on conflicts it asks to switch to that branch, where `git merge --no-ff` stops for the IDE and the operation bar. This needs git 2.40 or newer.

## GitHub access

GitHub access reuses Git Credential Manager: the app asks for the pinned account's token with `git credential fill` (GCM shows its sign-in window the first time) and keeps its copy in memory only (GCM keeps the credential in its own store). After the first successful API call with a token, the app runs `git credential approve`, as git does after a push, so GCM keeps a token from a new sign-in. "Sign in again" in Settings, Accounts runs `git credential reject` and signs in anew. PRs and checks are loaded on repo switch, Sync, after a background fetch that brought something new, and on window focus at most every two minutes (can be turned off in Settings, General). `GIT_MANAGER_GITHUB_API` points the app at another API base (used by the tests).

## Reshape

Reshape runs `git rebase -i` with a todo written by the app (via `GIT_SEQUENCE_EDITOR`); messages are applied with `exec git commit --amend -F`, so git never opens an editor. State for in-progress operations and the undo log lives in `.git/git-manager/`.

## Staging

Staging works on the real index, so it matches what the IDE and `git status` show. Line staging builds a patch from the displayed diff and applies it with `git apply --cached`; a selection made on an outdated diff is refused.
