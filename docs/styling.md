# Styling and icons

Colors are CSS variables in `src/style.css`: the light set on `:root`, the dark set on `:root[data-theme="dark"]`. `data-theme` is set before the first paint by a small script in `index.html` and kept in sync by `src/theme.ts`, which also colors the native title bar. The sidebar and toolbar map the general tokens to their own (`--sidebar-*`, `--toolbar-*`), so their surfaces can differ from the panes without touching components.

File type icons come from [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) (MIT, the `material-icon-theme` package). A small Vite plugin in `vite.config.ts` turns its manifest into a lookup by file name and extension (`virtual:file-icons`, loaded on first use) and serves the SVGs from `/file-icons/`, copying only the file icons (about 640, 1.6 MB) and the license into the build; `src/fileIcons.ts` matches names the way VS Code does and picks the light variants in the light theme.

The app icon's source is `app-icon.svg`; regenerate every size with `npx -y pnpm@8.15.9 tauri icon app-icon.svg` (then delete the `android` and `ios` folders it adds).
