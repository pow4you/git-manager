import { diffWordsWithSpace } from "diff";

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

/** Above this many pairs to compare, the lines of a run are paired in their order. */
const MOST_PAIRS = 2500;

const wordsOf = (text: string) => text.match(/[\p{L}\p{N}_]+/gu) ?? [];

/** How much two lines have in common, 0 to 1, by their words. */
function likeness(a: string[], b: string[]): number {
  if (!a.length || !b.length) return 0;
  const left = new Map<string, number>();
  for (const w of a) left.set(w, (left.get(w) ?? 0) + 1);
  let same = 0;
  for (const w of b) {
    const n = left.get(w) ?? 0;
    if (n) {
      same++;
      left.set(w, n - 1);
    }
  }
  return (2 * same) / (a.length + b.length);
}

/** Which removed line became which added one, in order, so that the pairs are as alike as can be. */
function pairLines(dels: string[], adds: string[]): [number, number][] {
  if (dels.length === adds.length || dels.length * adds.length > MOST_PAIRS)
    return dels.slice(0, adds.length).map((_, n) => [n, n]);
  const [a, b] = [dels.map(wordsOf), adds.map(wordsOf)];
  // best[i][j]: the most likeness that lines from i and j on can add up to.
  const best = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  const alike = a.map((x) => b.map((y) => likeness(x, y)));
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) best[i][j] = Math.max(best[i + 1][j], best[i][j + 1], alike[i][j] + best[i + 1][j + 1]);
  const pairs: [number, number][] = [];
  for (let i = 0, j = 0; i < a.length && j < b.length; ) {
    if (alike[i][j] && best[i][j] === alike[i][j] + best[i + 1][j + 1]) pairs.push([i++, j++]);
    else if (best[i][j] === best[i + 1][j]) i++;
    else j++;
  }
  return pairs;
}

/** The changed words of a hunk's lines, by line index. Each run of removed lines is paired with the
 * added lines right after it. */
export function changedWords(lines: { kind: string; text: string }[]): Map<number, Ranges> {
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
    const text = (i: number) => plain(lines[i].text);
    for (const [d, a] of pairLines(dels.map(text), adds.map(text))) {
      const r = pairRanges(text(dels[d]), text(adds[a]));
      if (!r) continue;
      if (r.del.length) out.set(dels[d], r.del);
      if (r.add.length) out.set(adds[a], r.add);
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
