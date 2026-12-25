# Development

Building, testing and running the app from source, on Windows, macOS or Linux.

## Requirements

- git 2.40+ on PATH
- Rust (stable, via rustup) and, on Windows, the MSVC build tools and WebView2
- Node 22.12+ (needed by Vite 8 and Vitest 5) and pnpm 10 or newer

```sh
pnpm install
pnpm tauri dev
```

## Tests

```sh
(cd src-tauri && cargo test)
pnpm test
```

`pnpm test` runs the TypeScript unit tests (vitest). The fixture tests create throwaway repositories in the temp dir with a local bare repository as the remote, so nothing is pushed anywhere.

## UI without Tauri

`pnpm dev` alone serves the UI at http://localhost:1420. Outside Tauri it uses `src/dev/mock-ipc.ts`, which replays backend output recorded in `src/dev/fixture.json` (regenerate with the ignored `dump_ui_fixture` test). Staging and deleting only pretend to succeed there. `?media=http://localhost:8123/` adds pictures, sounds and documents to Changes from a folder you serve (see `media` in the mock for the file names). The fixture predates line counts, so the mock adds made-up counts and commit diffs for the trees and the preview.

## Tests on GitHub

`.github/workflows/test.yml` runs the frontend's tests, and the backend's on Windows, macOS and Linux, for every pull request and for what lands on `main`.

## Releases

`.github/workflows/release.yml` runs those tests, then builds the installers for Windows, macOS (Apple silicon and Intel) and Linux when a tag like `v0.0.45` or `dev0.0.M45` is pushed, and puts them on the draft release for that tag, with a `SHA256SUMS` file. Nothing is built when a test fails.

1. Set the version in `src-tauri/Cargo.toml` and commit. The numbers in the tag must be the same, or the workflow stops before building: Settings, Updates compares the two.
2. In Git Manager, New release on the tag. It saves the draft first and pushes the tag after, so the workflow finds the draft. A tag pushed any other way gets a new draft; `dev` tags are marked as pre-releases. A release made on GitHub's website with a new tag works too, but is public before its installers are there: GitHub starts nothing for a draft until it is published.
3. Wait until the build is done and look at the files, then Publish.

To build a tag again, run the workflow by hand with that tag; files of the same name are replaced.

The installers are not signed: Windows SmartScreen warns, and macOS opens the app only after it is allowed in Privacy & Security. The workflow uses pnpm 10, which installs from `pnpm-lock.yaml` as it is.
