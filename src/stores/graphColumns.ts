import { defineStore } from "pinia";
import { json, usePersisted } from "@/persisted";

export type GraphColumn = "author" | "sha" | "date";

/** Widths in pixels, inner padding included; the message column takes the rest. */
export const COLUMN_DEFAULTS: Record<GraphColumn, number> = { author: 128, sha: 92, date: 136 };
export const COLUMN_MIN = 40;
export const COLUMN_MAX = 480;

export const COLUMNS: GraphColumn[] = ["author", "sha", "date"];
/** Widths as CSS variables for the header and the rows. */
export const widthStyle = (widths: Record<GraphColumn, number>) =>
  Object.fromEntries(COLUMNS.map((c) => [`--col-${c}`, `${widths[c]}px`]));

/** Widths of the graph's columns, dragged in its header and kept. Plain state; the history
 * view-model (`columns`) resizes them. */
export const useGraphColumnsStore = defineStore("graphColumns", () => {
  const widths = usePersisted<Record<GraphColumn, number>>("graph-columns", { ...COLUMN_DEFAULTS }, json());
  return { widths };
});
