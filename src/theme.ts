import type { ThemePref } from "./api";

// The effective theme is `data-theme` on <html>: "light" or "dark". index.html sets it before the
// first paint from the last preference; this module follows the setting and the system.

const media = window.matchMedia("(prefers-color-scheme: dark)");
let pref: ThemePref = (localStorage.getItem("theme") as ThemePref | null) ?? "system";

function apply() {
  const dark = pref === "dark" || (pref === "system" && media.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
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
  localStorage.setItem("theme", next);
  apply();
  void applyWindow();
}

media.addEventListener("change", apply);
apply();
void applyWindow();
