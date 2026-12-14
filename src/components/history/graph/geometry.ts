// Sizes of the graph. Row height and lane geometry follow the root font size like the rem values
// in the CSS (--row-height is 1.6875rem, 27 px ≈ 13·φ^1.5). Scrolling and the SVG work in pixels, so they are measured.
import type { Row, Segment } from "@/api";

const REM = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
export const ROW = 1.6875 * REM;
export const LANE = 0.8125 * REM; // 13 px, the base unit
export const PAD = 0.5 * REM;
/** The metro colours, --lane-0 to --lane-8. */
const LANE_COLORS = 9;
/**
 * How far a row's lines reach past its top and bottom edge. Rows sit at multiples of 27 px, which
 * with display scaling (125 %, 150 %) fall between device pixels; lines that stop exactly at the
 * edge then leave a faint seam. Overlapping the next row by a pixel closes it.
 */
export const BLEED = 1;
/** Radius of the rounded corner where a line turns into its lane: about a third of a row. */
const CORNER = ROW / 3;

/** Very wide graphs are cut off rather than squeezing the subject column. */
export const graphWidth = (maxCols: number) => Math.min(Math.max(maxCols, 1), 16) * LANE + PAD;

/** The lanes a row draws in: its dot and the lines through it. */
export const rowCols = (row: Row) => Math.max(row.col, ...row.top.flat(), ...row.bottom.flat()) + 1;

/** How wide a row's lanes are: only its own, so its message starts right after them (Fork). */
export const lanesWidth = (row: Row) => graphWidth(rowCols(row));

export const laneX = (col: number) => PAD / 2 + col * LANE + LANE / 2;
export const laneColor = (col: number) => `var(--lane-${col % LANE_COLORS})`;

/**
 * A line of one half row, from lane a to lane b, as two paths. `straight` is the part that runs
 * along a lane to the row's edge; it is drawn with crisp edges, so it covers the same whole device
 * pixels in every row and the BLEED overlap with the next row adds no darker or wider spot.
 * `turn` is the rest, drawn smooth: for a bend, a rounded 90° corner along the node's row. In the
 * top half the line comes down lane a and turns into the node at b; in the bottom half it leaves
 * the node at a along the row and turns down into lane b. A straight segment has no turn.
 */
export function segmentPaths([a, b]: Segment, half: "top" | "bottom"): { straight: string; turn?: string } {
  const y0 = half === "top" ? -BLEED : ROW / 2;
  const y1 = half === "top" ? ROW / 2 : ROW + BLEED;
  const xa = laneX(a);
  const xb = laneX(b);
  if (a === b) return { straight: `M${xa} ${y0}V${y1}` };
  const dir = Math.sign(xb - xa);
  const r = Math.min(CORNER, Math.abs(xb - xa), ROW / 2);
  if (half === "top") {
    return { straight: `M${xa} ${y0}V${y1 - r}`, turn: `M${xa} ${y1 - r}Q${xa} ${y1} ${xa + dir * r} ${y1}H${xb}` };
  }
  return { straight: `M${xb} ${y0 + r}V${y1}`, turn: `M${xa} ${y0}H${xb - dir * r}Q${xb} ${y0} ${xb} ${y0 + r}` };
}
