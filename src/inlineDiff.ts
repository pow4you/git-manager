import { diffWordsWithSpace } from "diff";
import type { DiffLine } from "@/api";

/** Character ranges [start, end) of a line's text. */
export type Ranges = [number, number][];

/** Below these shares of unchanged text (of the shorter line, and of the longer one), two lines
 * count as different lines, not one line changed: marking most of a line says nothing. */
const MIN_SAME_SHORTER = 0.3;
const MIN_SAME_LONGER = 0.2;

/** Joins ranges that only whitespace separates, so a changed phrase reads as one mark. */
function joinRanges(ranges: Ranges, text: string): Ranges {
  const out: Ranges = [];
  for (const r of ranges) {
    const last = out[out.length - 1];
    if (last && !text.slice(last[1], r[0]).trim()) last[1] = r[1];
    else out.push([r[0], r[1]]);
  }
  return out;
}

const plain = (text: string) => text.replace(/\r$/, "");

/** What changed between a removed line and the added line that replaces it, or null when they are
 * too different to be one line changed. */
export function pairRanges(oldText: string, newText: string): { del: Ranges; add: Ranges } | null {
  const del: Ranges = [];
  const add: Ranges = [];
  let o = 0;
  let a = 0;
  let same = 0;
  for (const part of diffWordsWithSpace(oldText, newText)) {
    const len = part.value.length;
    if (part.added) {
      add.push([a, a + len]);
      a += len;
    } else if (part.removed) {
      del.push([o, o + len]);
      o += len;
    } else {
      o += len;
      a += len;
      same += part.value.trim().length;
    }
  }
  if (!del.length && !add.length) return null;
  const [shorter, longer] = [oldText.trim().length, newText.trim().length].sort((x, y) => x - y);
  if (!shorter || same / shorter < MIN_SAME_SHORTER || same / longer < MIN_SAME_LONGER) return null;
  return { del: joinRanges(del, oldText), add: joinRanges(add, newText) };
}

/** The changed words of a hunk's lines, by line index. Each run of removed lines is paired, line
 * by line, with the added lines right after it. */
export function changedWords(lines: DiffLine[]): Map<number, Ranges> {
  const out = new Map<number, Ranges>();
  let i = 0;
  while (i < lines.length) {
    if (lines[i].kind !== "-") {
      i++;
      continue;
    }
    const dels: number[] = [];
    while (i < lines.length && lines[i].kind === "-") dels.push(i++);
    const adds: number[] = [];
    while (i < lines.length && lines[i].kind === "+") adds.push(i++);
    for (let n = 0; n < Math.min(dels.length, adds.length); n++) {
      const r = pairRanges(plain(lines[dels[n]].text), plain(lines[adds[n]].text));
      if (!r) continue;
      if (r.del.length) out.set(dels[n], r.del);
      if (r.add.length) out.set(adds[n], r.add);
    }
  }
  return out;
}

/** Cuts pieces of text (highlighted tokens, or the whole line) at the edges of the ranges, and
 * says of each piece whether it lies in one. */
export function markRanges<T extends { content: string }>(pieces: T[], ranges: Ranges): (T & { changed: boolean })[] {
  const out: (T & { changed: boolean })[] = [];
  let pos = 0;
  let r = 0;
  for (const piece of pieces) {
    const text = piece.content;
    let start = 0;
    while (start < text.length) {
      const at = pos + start;
      while (r < ranges.length && ranges[r][1] <= at) r++;
      const inside = r < ranges.length && ranges[r][0] <= at;
      const edge = inside ? ranges[r][1] : r < ranges.length ? ranges[r][0] : Infinity;
      const end = Math.min(text.length, edge - pos);
      out.push({ ...piece, content: text.slice(start, end), changed: inside });
      start = end;
    }
    pos += text.length;
  }
  return out;
}
