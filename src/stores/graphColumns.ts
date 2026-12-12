import { defineStore } from "pinia";
import { json, usePersisted } from "@/persisted";

export type GraphColumn = "author" | "sha" | "date";

/** Widths in pixels, inner padding included; the message column takes the rest. */
const DEFAULTS: Record<GraphColumn, number> = { author: 128, sha: 92, date: 136 };
const MIN = 40;
const MAX = 480;

const COLUMNS: GraphColumn[] = ["author", "sha", "date"];
/** Widths as CSS variables for the header and the rows. */
export const widthStyle = (widths: Record<GraphColumn, number>) =>
  Object.fromEntries(COLUMNS.map((c) => [`--col-${c}`, `${widths[c]}px`]));

/** Widths of the graph's columns, dragged in its header and kept. */
export const useGraphColumnsStore = defineStore("graphColumns", () => {
  const widths = usePersisted<Record<GraphColumn, number>>("graph-columns", { ...DEFAULTS }, json());

  function resize(col: GraphColumn, width: number) {
    widths.value = { ...widths.value, [col]: Math.round(Math.min(MAX, Math.max(MIN, width))) };
  }

  /** The kept widths, with a default for any column a kept value lacks. */
  const current = () =>
    Object.fromEntries(COLUMNS.map((c) => [c, widths.value[c] ?? DEFAULTS[c]])) as Record<GraphColumn, number>;

  return { widths, resize, current };
});
