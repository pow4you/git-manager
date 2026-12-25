// Sizes of the graph. Row height and lane geometry follow the root font size like the rem values
// in the CSS. Scrolling and the SVG work in pixels, so they are measured. The row height also follows
// text size and density (src/display.ts, --row-height in the CSS).
import { computed } from "vue";
import type { Row, Segment } from "@/api";
import { rowRem } from "@/display";

const REM = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
/** A row's height in pixels. */
export const rowPx = computed(() => rowRem.value * REM);
export const LANE = 0.8125 * REM; // 13 px, the base unit
export const PAD = 0.5 * REM;
/** The metro colours, --lane-0 to --lane-8. */
const LANE_COLORS = 9;
/**
 * How far a row's lines reach past its top and bottom edge. Rows sit at multiples of their height,
 * which with display scaling (125 %, 150 %) falls between device pixels; lines that stop exactly at the
 * edge then leave a faint seam. Overlapping the next row by a pixel closes it.
 */
export const BLEED = 1;
/** Very wide graphs are cut off rather than squeezing the subject column. */
export const graphWidth = (maxCols: number) => Math.min(Math.max(maxCols, 1), 16) * LANE + PAD;

/** The lanes a row draws in: its dot and the lines through it. */
export const rowCols = (row: Row) => Math.max(row.col, ...row.top.flat(), ...row.bottom.flat()) + 1;

/** How wide a row's lanes are: only its own, so its message starts right after them (Fork). */
export const lanesWidth = (row: Row) => graphWidth(rowCols(row));

export const laneX = (col: number) => PAD / 2 + col * LANE + LANE / 2;
export const laneColor = (col: number) => `var(--lane-${col % LANE_COLORS})`;

/** Shapes for the dots, one per lane in turn. Five of them against nine colours, so a colour that comes back has another shape. */
const SHAPES = [
  (r: number) => `M${-r} 0a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`, // circle
  (r: number) => `M${-r} ${-r}h${2 * r}v${2 * r}h${-2 * r}z`, // square
  (r: number) => `M0 ${-1.4 * r}L${1.4 * r} 0L0 ${1.4 * r}L${-1.4 * r} 0z`, // diamond
  (r: number) => `M0 ${-1.3 * r}L${1.3 * r} ${r}H${-1.3 * r}z`, // triangle
  (r: number) => `M0 ${1.3 * r}L${1.3 * r} ${-r}H${-1.3 * r}z`, // triangle on its tip
];

/** The outline of a commit's dot around 0,0: a circle, or its lane's shape with colour-blind-safe lanes. */
export const dotPath = (col: number, r: number, shaped: boolean) => SHAPES[shaped ? col % SHAPES.length : 0](r);

/**
 * A line of one half row, from lane a to lane b, as two paths. `straight` is the part that runs
 * along a lane to the row's edge; it is drawn with crisp edges, so it covers the same whole device
 * pixels in every row and the BLEED overlap with the next row adds no darker or wider spot.
 * `turn` is the rest, drawn smooth: for a bend, a rounded 90° corner along the node's row. In the
 * top half the line comes down lane a and turns into the node at b; in the bottom half it leaves
 * the node at a along the row and turns down into lane b. A straight segment has no turn.
 */
export function segmentPaths([a, b]: Segment, half: "top" | "bottom"): { straight: string; turn?: string } {
  const ROW = rowPx.value;
  const y0 = half === "top" ? -BLEED : ROW / 2;
  const y1 = half === "top" ? ROW / 2 : ROW + BLEED;
  const xa = laneX(a);
  const xb = laneX(b);
  if (a === b) return { straight: `M${xa} ${y0}V${y1}` };
  const dir = Math.sign(xb - xa);
  const r = Math.min(ROW / 3, Math.abs(xb - xa), ROW / 2);
  if (half === "top") {
    return { straight: `M${xa} ${y0}V${y1 - r}`, turn: `M${xa} ${y1 - r}Q${xa} ${y1} ${xa + dir * r} ${y1}H${xb}` };
  }
  return { straight: `M${xb} ${y0 + r}V${y1}`, turn: `M${xa} ${y0}H${xb - dir * r}Q${xb} ${y0} ${xb} ${y0 + r}` };
}
