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
