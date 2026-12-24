import { computed, reactive } from "vue";
import type { Density, LaneColors, Settings, TextSize } from "./gateway/app";
import { oneOf, readStored, writeStored } from "./persisted";

// How the app shows text, rows and the graph's lanes (Settings › General): `data-text`,
// `data-density` and `data-lanes` on <html>, which src/style.css reads. index.html sets them before
// the first paint from the last choice; the app view-model calls `showDisplay` when it changes.

type Display = Pick<Settings, "laneColors" | "textSize" | "density">;

export const LANE_COLORS: readonly LaneColors[] = ["metro", "safe"];
export const TEXT_SIZES: readonly TextSize[] = ["normal", "large", "larger"];
export const DENSITIES: readonly Density[] = ["compact", "normal", "comfortable"];

/** --text-scale and --row-base in src/style.css, for the graph, which places its rows in pixels. */
export const TEXT_SCALE: Record<TextSize, number> = { normal: 1, large: 1.125, larger: 1.25 };
export const ROW_REM: Record<Density, number> = { compact: 1.4375, normal: 1.6875, comfortable: 2.0625 };

const laneCodec = oneOf(LANE_COLORS);
const textCodec = oneOf(TEXT_SIZES);
const densityCodec = oneOf(DENSITIES);

/** The last choice, before the settings have loaded. */
export const storedDisplay = (): Display => ({
  laneColors: readStored("lane-colors", "metro", laneCodec),
  textSize: readStored("text-size", "normal", textCodec),
  density: readStored("density", "normal", densityCodec),
});

/** What the page shows now. */
export const display = reactive<Display>({ laneColors: "metro", textSize: "normal", density: "normal" });

/** A row's height in rem. */
export const rowRem = computed(() => ROW_REM[display.density] * TEXT_SCALE[display.textSize]);

export function showDisplay(next: Display) {
  Object.assign(display, next);
  writeStored("lane-colors", next.laneColors, laneCodec);
  writeStored("text-size", next.textSize, textCodec);
  writeStored("density", next.density, densityCodec);
  Object.assign(document.documentElement.dataset, { lanes: next.laneColors, text: next.textSize, density: next.density });
}
