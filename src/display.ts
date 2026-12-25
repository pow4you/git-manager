import { computed, reactive } from "vue";
import type { ColorVision, Density, DisplayChoice, Settings, SystemDisplay } from "./gateway/app";
import { json, number, oneOf, readStored, writeStored } from "./persisted";

// How the app shows text, rows, colours and the graph's dots (Settings › Accessibility, and the rows
// in General): `data-vision`, `data-contrast` and `data-density` on <html>, which src/style.css
// reads, and --text-scale there. index.html sets them before the first paint from the last choice;
// the app view-model calls `showDisplay` when it changes.

type Display = Pick<Settings, "colorVision" | "laneShapes" | "highContrast" | "textScale" | "density">;

/** The usual colours, the set for everyone, then one for each way of seeing colours. */
export const COLOR_VISIONS: readonly ColorVision[] = ["usual", "universal", "protan", "deutan", "tritan", "mono"];
export const DENSITIES: readonly Density[] = ["compact", "normal", "comfortable"];

/** Text size in percent: what can be set, and what Reset goes back to. */
export const TEXT_SIZE = { least: 80, most: 200, step: 5, usual: 100 };
/** A size someone typed, made one that can be set; null when it is no number. */
export function textSizeFrom(typed: string): number | null {
  const n = Math.round(Number(typed));
  return typed.trim() && Number.isFinite(n) ? Math.min(TEXT_SIZE.most, Math.max(TEXT_SIZE.least, n)) : null;
}

/** --row-base in src/style.css, for the graph, which places its rows in pixels. */
export const ROW_REM: Record<Density, number> = { compact: 1.4375, normal: 1.6875, comfortable: 2.0625 };

const visionCodec = oneOf(COLOR_VISIONS);
const densityCodec = oneOf(DENSITIES);

/** What counts when neither the user nor the system chose. */
export const USUAL: Pick<Settings, DisplayChoice> = { colorVision: "usual", laneShapes: false, highContrast: false, textScale: TEXT_SIZE.usual };

/** Whether `choice` is as the system has it: it says something about it, and nothing was picked here. */
export const followsSystem = (choice: DisplayChoice, own: readonly DisplayChoice[], system: SystemDisplay | null) =>
  !own.includes(choice) && system?.[choice] != null;

/** What is shown: what was picked here, else what the system says, else the usual. */
export function shownDisplay(saved: Settings, system: SystemDisplay | null): Display {
  const pick = <K extends DisplayChoice>(choice: K): Settings[K] =>
    saved.ownDisplay.includes(choice) ? saved[choice] : ((system?.[choice] ?? USUAL[choice]) as Settings[K]);
  return { colorVision: pick("colorVision"), laneShapes: pick("laneShapes"), highContrast: pick("highContrast"), textScale: pick("textScale"), density: saved.density };
}

/** The last choice, before the settings have loaded. */
export const storedDisplay = (): Display => ({
  colorVision: readStored("color-vision", "usual", visionCodec),
  laneShapes: readStored("lane-shapes", false, json<boolean>()),
  highContrast: readStored("high-contrast", false, json<boolean>()),
  textScale: readStored("text-scale", TEXT_SIZE.usual, number),
  density: readStored("density", "normal", densityCodec),
});

/** What the page shows now. */
export const display = reactive<Display>({ colorVision: "usual", laneShapes: false, highContrast: false, textScale: TEXT_SIZE.usual, density: "normal" });

/** A row's height in rem. */
export const rowRem = computed(() => (ROW_REM[display.density] * display.textScale) / 100);

export function showDisplay(next: Display) {
  Object.assign(display, next);
  writeStored("color-vision", next.colorVision, visionCodec);
  writeStored("lane-shapes", next.laneShapes, json<boolean>());
  writeStored("high-contrast", next.highContrast, json<boolean>());
  writeStored("text-scale", next.textScale, number);
  writeStored("density", next.density, densityCodec);
  const page = document.documentElement;
  Object.assign(page.dataset, { vision: next.colorVision, contrast: next.highContrast ? "high" : "usual", density: next.density });
  page.style.setProperty("--text-scale", String(next.textScale / 100));
}
