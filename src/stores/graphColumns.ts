import { defineStore } from "pinia";
import { json, usePersisted } from "@/persisted";

export type GraphColumn = "author" | "sha" | "date";

/** Widths in pixels; the message column takes the rest. */
const DEFAULTS: Record<GraphColumn, number> = { author: 150, sha: 64, date: 128 };
const MIN = 40;
const MAX = 480;

/** Widths of the graph's columns, dragged in its header and kept. */
export const useGraphColumnsStore = defineStore("graphColumns", () => {
  const widths = usePersisted<Record<GraphColumn, number>>("graph-columns", { ...DEFAULTS }, json());

  function resize(col: GraphColumn, width: number) {
    widths.value = { ...widths.value, [col]: Math.round(Math.min(MAX, Math.max(MIN, width))) };
  }

  /** The widths as CSS variables for the header and the rows. */
  const style = () =>
    Object.fromEntries(
      (Object.keys(DEFAULTS) as GraphColumn[]).map((c) => [`--col-${c}`, `${widths.value[c] ?? DEFAULTS[c]}px`]),
    );

  return { widths, resize, style };
});
