# Development

Building, testing and running the app from source, with the notes from the original README for the main development machine (Windows, Node from WebStorm, pnpm through npx).

## Requirements

- git 2.40+ on PATH
- Rust (stable, via rustup) and, on Windows, the MSVC build tools and WebView2
- Node 22.12+ (needed by Vite 8 and Vitest 5) and pnpm 8

On this machine Node comes from WebStorm and pnpm through npx:

```powershell
$env:Path = "$env:APPDATA\JetBrains\WebStorm2026.2\node\versions\24.22.1;$env:USERPROFILE\.cargo\bin;$env:Path"
npx -y pnpm@8.15.9 install
npx -y pnpm@8.15.9 tauri dev
```

## Tests

```powershell
cd src-tauri; cargo test; cd ..
npx -y pnpm@8.15.9 test
```

`pnpm test` runs the TypeScript unit tests (vitest: fuzzy matching and branch order). The fixture tests create throwaway repositories in the temp dir with a local bare repository as the remote, so nothing is pushed anywhere.

## UI without Tauri

`npx -y pnpm@8.15.9 dev` alone serves the UI at http://localhost:1420. Outside Tauri it uses `src/dev/mock-ipc.ts`, which replays backend output recorded in `src/dev/fixture.json` (regenerate with the ignored `dump_ui_fixture` test). Staging and deleting only pretend to succeed there. The fixture predates line counts, so the mock adds made-up counts and commit diffs for the trees and the preview.

## Releases

`.github/workflows/release.yml` builds the installers for Windows, macOS (Apple silicon and Intel) and Linux when a tag like `v0.0.45` or `dev0.0.M45` is pushed, and puts them on the draft release for that tag.

1. Set the version in `src-tauri/Cargo.toml` and commit. The numbers in the tag must be the same, or the workflow stops before building: Settings, Updates compares the two.
2. In Git Manager, New release on the tag. It saves the draft first and pushes the tag after, so the workflow finds the draft. A tag pushed any other way gets a new draft; `dev` tags are marked as pre-releases.
3. Wait until the build is done and look at the files, then Publish.

To build a tag again, run the workflow by hand with that tag; files of the same name are replaced.

The installers are not signed: Windows SmartScreen warns, and macOS opens the app only after it is allowed in Privacy & Security. The workflow uses pnpm 10, which installs from `pnpm-lock.yaml` as it is.
