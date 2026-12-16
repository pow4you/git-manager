import type { PalettePref, ThemePref } from "./api";
import { oneOf, readStored, writeStored } from "./persisted";

// The effective theme is `data-theme` on <html>: "light" or "dark"; the palette is `data-palette`
// (src/palettes.css). index.html sets both before the first paint from the last preferences; this
// module follows the settings and the system.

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

function apply() {
  const dark = pref === "dark" || (pref === "system" && media.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  document.documentElement.dataset.palette = palette;
  void colorTitleBar();
}

/** Gives the native title bar the toolbar's colors (Windows 11; ignored elsewhere). */
async function colorTitleBar() {
  if (!("__TAURI_INTERNALS__" in window)) return;
  const css = getComputedStyle(document.documentElement);
  const background = css.getPropertyValue("--surface-toolbar").trim();
  const text = css.getPropertyValue("--toolbar-text").trim();
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_title_bar_color", { background, text });
  } catch {
    /* The title bar keeps the system colors. */
  }
}

/** Also colours the native title bar; `null` follows the system. Outside Tauri this does nothing. */
async function applyWindow() {
  if (!("__TAURI_INTERNALS__" in window)) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(pref === "system" ? null : pref);
  } catch {
    /* The title bar keeps the system colours. */
  }
}

export function setTheme(next: ThemePref) {
  if (next === pref) return;
  pref = next;
  writeStored(THEME_KEY, next, themeCodec);
  apply();
  void applyWindow();
}

export function setPalette(next: PalettePref) {
  if (next === palette) return;
  palette = next;
  writeStored(PALETTE_KEY, next, paletteCodec);
  apply();
}

media.addEventListener("change", apply);
apply();
void applyWindow();
