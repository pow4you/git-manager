import type { PalettePref, ThemePref } from "./gateway/app";
import { oneOf, readStored, writeStored } from "./persisted";

// The effective theme is `data-theme` on <html>: "light" or "dark"; the palette is `data-palette`
// (src/palettes.css). index.html sets both before the first paint from the last preferences; this
// module follows the settings and the system. The native window (title bar) follows through
// `followTheme`, which the app view-model subscribes to.

const media = window.matchMedia("(prefers-color-scheme: dark)");
/** The stored preference, as plain text (index.html reads the same key before the first paint). */
export const THEME_KEY = "theme";
export const themeCodec = oneOf<ThemePref>(["system", "light", "dark"]);

let pref: ThemePref = readStored(THEME_KEY, "system", themeCodec);

/** The palettes, in the order Settings shows them; "classic" is the tokens in style.css. */
export const PALETTES: readonly PalettePref[] = ["classic", "graphite", "paper", "harbor", "violet"];
export const PALETTE_KEY = "palette";
export const paletteCodec = oneOf<PalettePref>(PALETTES);

let palette: PalettePref = readStored(PALETTE_KEY, "classic", paletteCodec);

/** What the window shows once the page has: the preference, and the toolbar's colors. */
export interface AppliedTheme {
  pref: ThemePref;
  background: string;
  text: string;
}

let follower: ((applied: AppliedTheme) => void) | null = null;

function apply() {
  const dark = pref === "dark" || (pref === "system" && media.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  document.documentElement.dataset.palette = palette;
  if (!follower) return;
  const css = getComputedStyle(document.documentElement);
  follower({ pref, background: css.getPropertyValue("--surface-toolbar").trim(), text: css.getPropertyValue("--toolbar-text").trim() });
}

/** Calls `handler` now and after every change of theme or palette, for the native window. */
export function followTheme(handler: (applied: AppliedTheme) => void) {
  follower = handler;
  apply();
}

export function setTheme(next: ThemePref) {
  if (next === pref) return;
  pref = next;
  writeStored(THEME_KEY, next, themeCodec);
  apply();
}

export function setPalette(next: PalettePref) {
  if (next === palette) return;
  palette = next;
  writeStored(PALETTE_KEY, next, paletteCodec);
  apply();
}

media.addEventListener("change", apply);
apply();
