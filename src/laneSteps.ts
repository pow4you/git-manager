// Moving from lane to lane in the graph with the keyboard (Shift+Left, Shift+Right).
import type { Row } from "./gateway/history";

type Lines = Pick<Row, "col" | "top" | "bottom">;

/** The lanes with a line or a dot in a row, at its upper or lower edge. */
const above = (r: Lines) => r.top.map((s) => s[0]);
const below = (r: Lines) => r.bottom.map((s) => s[1]);

/**
 * The row Shift+Left (`dir` −1) or Shift+Right (1) goes to from row `from`: the nearest commit on the
 * next lane to that side that runs past this row. Without one, the nearest commit further to that side,
 * and with none of those either, the same row.
 */
export function laneStep(rows: Lines[], from: number, dir: -1 | 1): number {
  const here = rows[from];
  if (!here) return from;
  const beyond = (col: number) => (dir < 0 ? col < here.col : col > here.col);
  const lanes = [...new Set([...above(here), ...below(here)])].filter(beyond).sort((a, b) => (a - b) * dir);
  for (const lane of lanes) {
    const found = onLane(rows, from, lane);
    if (found !== null) return found;
  }
  for (let n = 1; from - n >= 0 || from + n < rows.length; n++) {
    for (const i of [from + n, from - n]) if (rows[i] && beyond(rows[i].col)) return i;
  }
  return from;
}

/** The nearest commit on `lane`, following its line down and up from row `from`; down wins a tie. */
function onLane(rows: Lines[], from: number, lane: number): number | null {
  const follow = (step: -1 | 1, leaves: (r: Lines) => number[]) => {
    for (let i = from; leaves(rows[i]).includes(lane); i += step) {
      const next = rows[i + step];
      if (!next) return null;
      if (next.col === lane) return i + step;
    }
    return null;
  };
  const down = follow(1, below);
  const up = follow(-1, above);
  if (down === null || up === null) return down ?? up;
  return down - from <= from - up ? down : up;
}
