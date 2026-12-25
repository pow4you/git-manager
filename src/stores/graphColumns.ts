import { defineStore } from "pinia";
import { json, usePersisted } from "@/persisted";

export type GraphColumn = "author" | "sha" | "date";

/** Widths in pixels at the usual text size, inner padding included; the message column takes the rest. */
export const COLUMN_DEFAULTS: Record<GraphColumn, number> = { author: 128, sha: 92, date: 136 };
export const COLUMN_MIN = 40;
export const COLUMN_MAX = 480;

export const COLUMNS: GraphColumn[] = ["author", "sha", "date"];
/** Widths as CSS variables for the header and the rows; they grow with the text. */
export const widthStyle = (widths: Record<GraphColumn, number>, scale: number) =>
  Object.fromEntries(COLUMNS.map((c) => [`--col-${c}`, `${widths[c] * scale}px`]));

/** What the lanes and the message keep before a column goes, and which goes first. */
const LEAST_MESSAGE = 260;
const GOES_FIRST: GraphColumn[] = ["sha", "author", "date"];
/** The columns a pane this wide has room for. */
export function columnsThatFit(widths: Record<GraphColumn, number>, scale: number, pane: number): GraphColumn[] {
  let fit = COLUMNS;
  for (const gone of GOES_FIRST) {
    if (fit.reduce((sum, c) => sum + widths[c] * scale, LEAST_MESSAGE * scale) <= pane) break;
    fit = fit.filter((c) => c !== gone);
  }
  return fit;
}

/** Widths of the graph's columns, dragged in its header and kept. Plain state; the history
 * view-model (`columns`) resizes them. */
export const useGraphColumnsStore = defineStore("graphColumns", () => {
  const widths = usePersisted<Record<GraphColumn, number>>("graph-columns", { ...COLUMN_DEFAULTS }, json());
  return { widths };
});
