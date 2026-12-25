# Styling and icons

Colors are CSS variables in `src/style.css`: the light set on `:root`, the dark set on `:root[data-theme="dark"]`. `data-theme` is set before the first paint by a small script in `index.html` and kept in sync by `src/theme.ts`, which also colors the native title bar. The sidebar and toolbar map the general tokens to their own (`--sidebar-*`, `--toolbar-*`), so their surfaces can differ from the panes without touching components: `data-surface="sidebar"` or `"toolbar"` on their root does it, and a popup inside one (the toolbar's dropdowns) has `data-surface="page"` to be on the page's colours again.

Those colours are the classic palette. Four more are in `src/palettes.css` (Graphite, Paper, Harbor, Violet), picked under Settings › General and set as `data-palette` on `<html>` the same way as the theme. Each sets the same colour tokens in light and in dark; sizes, timing, shadows and the graph lanes are shared. An element with its own `data-palette` takes that palette's colours, which is how the previews in Settings show them. Harbor's sidebar and toolbar stay navy in light mode, so inside them it uses its dark accent, tints and badges, and `--sidebar-scheme` / `--toolbar-scheme` give them dark scrollbars. Text is at least 4.5:1 on every surface in every palette; `src/palettes.css` is written from the palette canvas, so change a colour there and in the canvas together.

Sizes follow the golden ratio: the tokens at the top of `src/style.css` give type in steps of √φ from a 13 px base (`--fs-*`), Fibonacci spacing (`--s2` to `--s55`), heights (`--h-*`, `--row-height`), radii, and the pane widths (sidebar : detail : graph = 1 : φ : φ³). New CSS uses these tokens rather than raw `rem` values. The UI font is Geist and the code font Geist Mono, bundled through `@fontsource-variable` and imported in `src/main.ts`.

Components are styled with Tailwind classes on the element itself (since M36), so everything that shapes an element can be read in one place. Tailwind knows only the tokens: the `@theme inline reference` block in `src/style.css` maps them to classes, and Tailwind's own palette, spacing and type scale are not there. Numbers in a class are pixels on the scale (`p-13`, `gap-8`, `text-16`, `rounded-8`); heights and colours have names (`h-row`, `h-control`, `bg-bg-hover`, `text-muted`, `border-border`); every class points straight at its token, so the theme and the sidebar and toolbar surfaces still apply. Motion takes 111, 333, 666 or 1333 ms (`--dur-fast`, `--dur`, `--dur-slow`, `--dur-loop`, or `duration-111` and so on). `src/styleRules.test.ts` checks the durations, and that no class name a stylesheet styles is also a Tailwind class. Nothing styles a component from outside it any more: no scoped `<style>` blocks, and `style.css` keeps only a base that has no element of its own (the page, the surfaces, form fields' focus ring, keyframes, reduced motion, drag-and-drop state). `src/styleProgress.test.ts` keeps it that way. Behaviour that is hard to get right comes from Reka UI under the `ui/` parts: dialogs and the search palette (Dialog), selects (Select), the context menu (DropdownMenu, opened at the pointer) and the toolbar's dropdowns (Popover).

Behaviour that is tedious to get right by hand comes from [Reka UI](https://reka-ui.com) (headless, no CSS of its own): `ui/dialog/DialogFrame` uses its Dialog (focus trap, focus back to the opener) and `ui/Select` its Select. Escape stays with `src/layers.ts`, so the newest menu, list or dialog closes first.

Selects are `ui/Select` with `SelectOption`s in the slot (or an `options` list); menus are `ui/ContextMenu`, and it and the tooltip are placed by [Floating UI](https://floating-ui.com) so they stay on screen.

`ui/Button` is the app's one button: `variant` (default, primary, danger, quiet, tab, link), `icon` (square), `pressed` (a toggle that is on, an open dropdown) and `active` (the chosen tab). A ui/ element joins its own classes with the box's through `cn()` (`src/cn.ts`, tailwind-merge), so the later class of a kind wins and a box can resize or recolour a button with a plain class. The global `button` rules in `style.css` skip it and stay only for the buttons not moved yet.

## Moving a component to classes

One folder at a time; each step leaves the app looking the same. Go bottom-up: a class a box puts on a child loses to that child's own `<style scoped>` rule (it is more specific), so move the shared parts a folder uses (in `ui/`) first. The other way round is safe: a parent not moved yet still wins over a child already on classes.

1. Buttons: `<button class="primary">` becomes `<Button variant="primary">` (`quiet`, `danger`, `tab` with `active`, `link`; `.icon` is the `icon` prop, `.pressed` the `pressed` prop). `type`, `title`, `disabled` and `@click` pass through.
2. Each rule of the `<style scoped>` block becomes classes on the element it styles, using the table below. Hover is `hover:`, `:disabled` is `disabled:`, a state class is `:class="{ 'text-accent': on }"`.
3. A rule that reaches into a child (`:deep(...)`, `.row:hover .star`) becomes a class or prop on the child itself; a parent's hover can be `group` on the parent and `group-hover:` on the child. The one exception is a default for content that comes in a slot, such as the spacing of paragraphs in a dialog's body: it is written as `[:where(&)_p]:mb-8` on the box, which matches with no weight (`:where`), so any class on the paragraph itself still wins. A shared part whose margin a dialog may change takes `cn()` like the ui/ elements (DialogField, WarningNote, DialogHeader, DialogFooter).
4. Merge a component into its parent when it is used in one place only, is one or a few elements with no logic beyond a click handler or a translated string, and its name says nothing the markup doesn't. Boxes that arrange children, anything reused and anything with real logic stay their own file.
5. Delete the `<style>` block when it is empty. Keep a class name that `scripts/doc-screenshots.mjs` or a not-yet-moved parent still selects (a hook), and drop it once nothing does.
6. Check: `vitest run` (the style rules), and the screen in light and dark. `src/styleProgress.test.ts` counts what is still away from its element (`<style>` blocks, `:deep`, `:slotted`, native buttons, global rules); a count may only go down, and the test names the number to lower when you have moved something.

| Was | Class |
| --- | --- |
| `var(--s2)` … `var(--s55)` | `p-2` … `p-55`, also `m-`, `gap-`, `w-`, `h-`, `inset-`; negative `-mr-5` |
| `var(--fs-xs)` `--fs-sm` `--fs` `--fs-md` `--fs-lg` `--fs-xl` | `text-10` `text-12` `text-13` `text-16` `text-21` `text-26` |
| `var(--h-pill)` `--h-line` `--row-height` `--h-control` `--h-bar` | `h-pill` `h-line` `h-row` `h-control` `h-bar` (`size-`, `leading-` too) |
| `var(--radius)` `var(--radius-lg)` | `rounded-8` `rounded-13` |
| `var(--text)` `--text-muted` `--accent` `--danger` `--ok` `--warn` | `text-fg` `text-muted` `text-accent` `text-danger` `text-ok` `text-warn` |
| `var(--bg)` `--bg-subtle` `--bg-hover` `--bg-selected` | `bg-bg` `bg-bg-subtle` `bg-bg-hover` `bg-bg-selected` |
| `border: 0.0625rem solid var(--border)` | `border border-border` (`border-t`, `border-b` …) |
| overflow hidden, ellipsis, nowrap | `truncate` |
| `font-family: var(--mono)`, `font-weight: 600` | `font-mono`, `font-semibold` |
| `transition: … var(--dur-fast)` | `transition` (111 ms by default), or `duration-333` |

A size on the scale is always its token class: `p-3`, not `p-[0.1875rem]`; `text-12`, not `text-[0.75rem]`; `rounded-8`, not `rounded-[0.5rem]`. A spelled-out value stays put when the token changes, so `src/styleRules.test.ts` refuses one that equals a numbered token. The named heights (`pill`, `line`, `row`, `fold`, `control`, `tool`, `bar`) are used where the element is what the name says (an icon is a pill, a tree's status column is a fold); a 14 px checkbox stays `size-[0.875rem]`, since it is not a fold chevron and should not change when the fold does.

Arbitrary values are for one-off layout sizes (`min-w-[16.25rem]`), breakpoints (`max-[80rem]`), grid templates (`grid-cols-[auto_1fr]`) and `inherit` resets (decided 2026-12-19). A one-off that starts to repeat with the same meaning earns a token.

File type icons come from [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) (MIT, the `material-icon-theme` package). A small Vite plugin in `vite.config.ts` turns its manifest into a lookup by file name and extension (`virtual:file-icons`, loaded on first use) and serves the SVGs from `/file-icons/`, copying only the file icons (about 640, 1.6 MB) and the license into the build; `src/fileIcons.ts` matches names the way VS Code does and picks the light variants in the light theme.

The app icon's source is `app-icon.svg`; regenerate every size with `pnpm tauri icon app-icon.svg` (then delete the `android` and `ios` folders it adds). The Mac's is `app-icon-mac.svg`, the same logo on a white tile: `pnpm tauri icon app-icon-mac.svg -o <a temporary folder>`, and copy its `icon.icns` over `src-tauri/icons/icon.icns`. The README's banner (`docs/images/banner-light.svg` and `banner-dark.svg`) holds a copy of the logo, so change it there too.
