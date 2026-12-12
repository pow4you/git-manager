// Sizes of the graph. Row height and lane geometry follow the root font size like the rem values
// in the CSS (--row-height is 1.625rem). Scrolling and the SVG work in pixels, so they are measured.
import type { Row, Segment } from "@/api";

const REM = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
export const ROW = 1.625 * REM;
export const LANE = 0.875 * REM;
export const PAD = 0.5 * REM;
const LANE_COLORS = 8;

/** Very wide graphs are cut off rather than squeezing the subject column. */
export const graphWidth = (maxCols: number) => Math.min(Math.max(maxCols, 1), 16) * LANE + PAD;

/** Past this many lanes the subjects no longer share one column: each starts right after the
 * lanes of its own row, so a few wide stretches do not push every subject far to the right. */
export const STAGGER_AFTER = 5;

/** The lanes a row draws in: its dot and the lines through it. */
export const rowCols = (row: Row) => Math.max(row.col, ...row.top.flat(), ...row.bottom.flat()) + 1;

/** How wide a row's lanes are: the whole graph's, or the row's own in a wide graph. */
export const lanesWidth = (row: Row, maxCols: number) =>
  graphWidth(maxCols > STAGGER_AFTER ? rowCols(row) : maxCols);

export const laneX = (col: number) => PAD / 2 + col * LANE + LANE / 2;
export const laneColor = (col: number) => `var(--lane-${col % LANE_COLORS})`;

/** A line from lane a at y0 to lane b at y1: straight, or an S-curve between two lanes. */
export function segmentPath([a, b]: Segment, y0: number, y1: number): string {
  if (a === b) return `M${laneX(a)} ${y0}V${y1}`;
  const mid = (y0 + y1) / 2;
  return `M${laneX(a)} ${y0}C${laneX(a)} ${mid} ${laneX(b)} ${mid} ${laneX(b)} ${y1}`;
}
