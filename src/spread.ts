// The window that spread (staggered) commit dates fall in: dates, weekdays and hours. Used by
// Spread commit dates and by Stagger dates in the splitter. Times are Unix seconds.
import { fromLocalInput, nowSecs, toDateInput } from "./when";

export interface SpreadWindow {
  fromDate: string;
  toDate: string;
  /** Indexed like Date.getDay(): Sunday first. */
  weekdays: boolean[];
  hourFrom: number;
  hourTo: number;
}

export const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
/** Monday first, for the checkboxes. */
export const DAY_ORDER = [1, 2, 3, 4, 5, 6, 0];

/** Weekdays 9:00 to 18:00, from the day of `from` to today. */
export function defaultWindow(from: number = nowSecs()): SpreadWindow {
  return {
    fromDate: toDateInput(from),
    toDate: toDateInput(nowSecs()),
    weekdays: [false, true, true, true, true, true, false],
    hourFrom: 9,
    hourTo: 18,
  };
}

/** Allowed stretches of time: the chosen weekdays and hours between the two dates, not before
 * `minTime` and not in the future. */
export function segments(w: SpreadWindow, minTime: number): [number, number][] {
  const from = fromLocalInput(w.fromDate);
  const to = fromLocalInput(w.toDate);
  if (from === null || to === null || w.hourTo <= w.hourFrom) return [];
  const out: [number, number][] = [];
  const d = new Date(from * 1000);
  const last = new Date(to * 1000);
  for (let guard = 0; d <= last && guard < 4000; guard++) {
    if (w.weekdays[d.getDay()]) {
      const a = new Date(d);
      a.setHours(w.hourFrom, 0, 0, 0);
      const b = new Date(d);
      b.setHours(w.hourTo, 0, 0, 0);
      const lo = Math.max(a.getTime() / 1000, minTime);
      const hi = Math.min(b.getTime() / 1000, nowSecs());
      if (hi > lo) out.push([lo, hi]);
    }
    d.setDate(d.getDate() + 1);
  }
  return out;
}

/** A stable value in [-1, 1] per key, so the spacing looks uneven but does not change on every
 * redraw. Commit hashes are read as hex; other keys are hashed (FNV-1a). */
export function jitter(key: string): number {
  let n: number;
  if (/^[0-9a-f]{8}/i.test(key)) n = parseInt(key.slice(0, 8), 16);
  else {
    n = 0x811c9dc5;
    for (let i = 0; i < key.length; i++) n = Math.imul(n ^ key.charCodeAt(i), 0x01000193) >>> 0;
  }
  return (n / 0xffffffff) * 2 - 1;
}

/** Less room per commit than this looks machine-made (31 commits a minute apart). */
export const MIN_GAP = 10 * 60;

/** One time per key, in order and unevenly spaced across the segments, or why the window is
 * too small. */
export function spread(keys: string[], segs: [number, number][]): number[] | string {
  const n = keys.length;
  if (!n) return [];
  const total = segs.reduce((s, [a, b]) => s + (b - a), 0);
  if (total < n * MIN_GAP)
    return `The window leaves less than ${MIN_GAP / 60} minutes per commit: widen the dates, days or hours.`;
  const spacing = total / n;
  const out: number[] = [];
  keys.forEach((key, i) => {
    let pos = spacing * (i + 0.5 + 0.35 * jitter(key));
    let t = 0;
    for (const [a, b] of segs) {
      if (pos <= b - a) {
        t = Math.round(a + pos);
        break;
      }
      pos -= b - a;
    }
    if (!t) t = Math.round(segs[segs.length - 1][1]);
    if (out.length && t <= out[out.length - 1]) t = out[out.length - 1] + 1;
    out.push(t);
  });
  return out;
}
