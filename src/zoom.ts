import { readStored, writeStored } from "./persisted";
import type { Codec } from "./persisted";

// The whole app's zoom, like a browser's page zoom: Tauri scales the webview, so rem and px,
// icons and the history graph all grow or shrink together. Saved in Settings; also kept in
// localStorage so the last level comes back before the settings have loaded.

/** The levels Ctrl+= and Ctrl+- step through, as a browser's do. */
export const ZOOM_STEPS: readonly number[] = [0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2];

export const ZOOM_KEY = "zoom";
/** Only one of the steps reads back; anything else falls back to 100 %. */
export const zoomCodec: Codec<number> = {
  read: (raw) => (ZOOM_STEPS.includes(Number(raw)) ? Number(raw) : undefined),
  write: (value) => String(value),
};

/** The step `dir` steps from `level` (−1 smaller, +1 larger), or the same at either end. */
export function stepZoom(level: number, dir: -1 | 1): number {
  const i = ZOOM_STEPS.findIndex((z) => z >= level - 0.001);
  const at = i < 0 ? ZOOM_STEPS.length - 1 : ZOOM_STEPS[i] > level + 0.001 && dir > 0 ? i - 1 : i;
  return ZOOM_STEPS[Math.min(ZOOM_STEPS.length - 1, Math.max(0, at + dir))];
}

/** As shown: "110 %". */
export const zoomLabel = (level: number) => `${Math.round(level * 100)} %`;

let current = 1;

/** Scales the window to `level`. Outside Tauri it only remembers the level. */
export function applyZoom(level: number) {
  const next = ZOOM_STEPS.includes(level) ? level : 1;
  if (next === current) return;
  current = next;
  writeStored(ZOOM_KEY, next, zoomCodec);
  if (!("__TAURI_INTERNALS__" in window)) return;
  void import("@tauri-apps/api/webview")
    .then(({ getCurrentWebview }) => getCurrentWebview().setZoom(next))
    .catch(() => {
      /* The window stays at its size. */
    });
}

if (typeof window !== "undefined") applyZoom(readStored(ZOOM_KEY, 1, zoomCodec));
