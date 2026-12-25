<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg" />
    <img src="docs/images/banner-light.svg" alt="Git Manager: branch and history work, without memorising rebase" width="100%" />
  </picture>
</h1>

A desktop Git client for branch and history work: a readable commit graph, careful staging, and tools for splitting, reshaping and reorganising commits without turning every operation into a terminal session.

Git Manager keeps the calm, plain-language feel of a simple Git GUI, but goes further where history gets messy. It can split a pile of changes into commits and branches, move commits between branches, rebuild a branch as child branches, schedule pushes, and undo ref-changing operations. Diffs are shown read-only in the app; editing and conflict resolution are handed to your IDE.

![Git Manager showing the commit graph, branch sidebar and commit detail](docs/images/overview.png)

## Highlights

- **A graph you can read.** Fork-style lanes in the colours of Vienna's U-Bahn and S-Bahn lines, with the default branch held in the first column. Branch labels, stash rows, folded merges, author pictures, and hover highlighting make it easier to follow where work came from.
- **Split changes by what they do.** The split button cuts staged or uncommitted changes into blocks at function, method, component, CSS-rule and similar boundaries, then groups blocks using evidence from the syntax tree: names added and used, renames, tests calling changed code, moved lines, and manifest/lockfile pairs.
- **Put commits on the branches they belong on.** Parent branches can model epics, features and deeper structures. Git Manager can suggest child or sibling branches for new commits, keep protected branches clean, and rebuild an existing branch as one merge commit per child branch.
- **Resplit existing history.** Drag commits into columns to create new branches from one messy branch. Dependencies and conflicts are checked before anything is written.
- **Reshape without memorising rebase.** Reorder, reword, squash, split or drop commits from the current branch, with the underlying Git command shown before you run an operation.
- **Search everything.** `Ctrl+P` searches actions, branches, tags, stashes, commits, files, repositories and settings. `Ctrl+B` opens the branch picker; `Ctrl+F` searches the graph by message, author, SHA or path.
- **GitHub without another login system.** Account profiles are pinned per repository and GitHub access reuses Git Credential Manager. Pull requests and CI status appear next to branches; repositories can be created, cloned and published from the app.
- **Releases with their files.** Draft a release from a tag with notes from the commits since the last one, see the build its tag started, attach files built on this computer to a draft (with a SHA256SUMS file and a check that they match the tag), and publish once everything is there. GitLab files go through the package registry.
- **Push now or later.** Queue a commit or push for a chosen time, or drip-feed a branch's unpushed commits one at a time at an interval or once a day.
- **Your IDE stays in charge of editing.** JetBrains IDEs, VS Code, Cursor, Zed and Sublime Text are detected automatically, or you can configure a custom command. Files open at the relevant line.

## Screenshots

| Changes and line staging | Reviewing a suggested split |
| --- | --- |
| ![Changes view with file tree and staged lines](docs/images/changes.png) | ![Review board with commits grouped into branch lanes](docs/images/review.png) |

| Resplit board | Branch picker |
| --- | --- |
| ![Resplit board with commits arranged into new branches](docs/images/resplit.png) | ![Branch picker with fuzzy search](docs/images/branch-picker.png) |

For a guided tour with numbered callouts, see [How to use Git Manager](docs/HOW-TO-USE.md).

## How it treats your repository

Git Manager is deliberately conservative about operations that rewrite refs:

- Many multi-branch operations are prepared **in memory** with `git merge-tree --write-tree`, `git commit-tree` and temporary indexes, leaving the work tree untouched until the result is known.
- Branch creation and other ref updates are applied in a single `git update-ref --stdin` transaction where possible.
- Reshape, resplit, merge, move, copy, revert, reset, branch rename/delete, commit splitting and date spreading record an **Undo** step.
- Staging works on the real Git index, so the app, your IDE and `git status` agree. Line staging applies a patch with `git apply --cached` and refuses selections made from an outdated diff.
- Menu items explain what they do in plain language and show the Git command on hover. Unavailable actions say why.
- GitHub tokens are obtained through Git Credential Manager; the app keeps its copy in memory only, while Git Credential Manager stores the credential in its own configured store.

That does not make history rewriting harmless — pushed commits, protected branches and uncommitted work still need care — but operations are previewed, refused when their assumptions no longer hold, and made undoable where Git allows it.

## Status

Git Manager is under active development. Milestone **M21** is built; the **M6 shakedown on real repositories is still pending**, so treat it as promising but not yet battle-tested. Most checks so far ran in the browser build with demo data rather than the desktop app. It is developed and used on Windows; macOS and Linux builds have not been checked yet. There are no packaged releases; build it from source.

The roadmap and design notes live in [PLAN.md](PLAN.md).

## Requirements

- Git **2.40 or newer** on `PATH`
- Rust stable, via rustup
- Node **22.12 or newer** (Vite 8 and Vitest 5 need it)
- pnpm **8**
- On Windows: MSVC build tools and WebView2

## Run from source

```sh
git clone https://github.com/pow4you/git-manager.git
cd git-manager
pnpm install
pnpm tauri dev
```

To build the desktop app:

```sh
pnpm tauri build
```

## Tests

```sh
cd src-tauri
cargo test
cd ..
pnpm test
```

The Rust fixture tests create throwaway repositories in the system temp directory, using a local bare repository as the remote. The TypeScript tests run with Vitest.

## UI without Tauri

The frontend can also run in a browser with recorded demo data:

```sh
pnpm dev
```

Then open <http://localhost:1420>. Outside Tauri, the UI uses the mock IPC layer in `src/dev/mock-ipc.ts`; staging and deleting only pretend to succeed there. This is also how the documentation screenshots are produced. Add `?gitlab` to the address to see the demo repository as a GitLab project, `?partial` as a partial clone, and `?release-files` with files on the draft release.

## Tech stack

- [Tauri 2](https://tauri.app/) desktop shell
- Vue 3, TypeScript and Pinia frontend
- Rust backend calling the Git CLI
- [tree-sitter-language-pack](https://github.com/kreuzberg-dev/tree-sitter-language-pack) (grammars and tags queries for 400+ languages) and [rubricator](https://github.com/eseifert/rubricator) (Pygments' 600 lexers in Rust) for symbol-aware commit splitting and message suggestions
- Shiki for syntax highlighting, vue-i18n for UI strings
- Material Icon Theme file icons

## Documentation

- [How to use Git Manager](docs/HOW-TO-USE.md): screenshots and a walkthrough of the main workflows
- [Features in detail](docs/features.md): every feature, one line each, grouped by area
- [How it works](docs/how-it-works.md): in-memory operations, reshape, staging and GitHub access underneath
- [Opening files in the IDE](docs/ide-integration.md): detection and the arguments used per IDE
- [Styling and icons](docs/styling.md): colour tokens, themes, file icons and the app icon
- [Development](docs/development.md): requirements, tests and the browser build in more detail
- [Plan and roadmap](PLAN.md): scope, decisions and milestones

## Licence

Git Manager is open source under the [MIT Licence](LICENSE). Copyright (c) 2026 Lea Zeilinger.
