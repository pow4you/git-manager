// Fuzzy matching for every search box (branch picker, search everything, graph search, sidebar
// filter), on fuzzysort. Matching and ranking are fuzzysort's; this adds a boost for favourites and
// recent use, and splits a text into plain and matched parts for highlighting.
import fuzzysort from "fuzzysort";

export interface Match<T> {
  item: T;
  /** fuzzysort's score (1 is exact, 0 no match) plus the boost. */
  score: number;
  /** Positions of the matched letters in the item's text. */
  positions: readonly number[];
}

export interface FindOptions<T> {
  /** The text an item is matched on. */
  text: (item: T) => string;
  /** Added to the score of a match, e.g. 0.1 for a favourite. Does not make a non-match match. */
  boost?: (item: T) => number;
  /** At most this many matches; 0 for all. */
  limit?: number;
}

/**
 * The items that match `query`, best first. An empty query matches every item, in the given
 * order. Words separated by spaces may match in any order.
 */
export function fuzzyFind<T>(query: string, items: readonly T[], opts: FindOptions<T>): Match<T>[] {
  const limit = opts.limit ?? 0;
  const q = query.trim();
  if (!q) {
    const all = limit ? items.slice(0, limit) : items;
    return all.map((item) => ({ item, score: 0, positions: [] }));
  }
  const boost = opts.boost ?? (() => 0);
  const found = fuzzysort.go(q, items, { key: opts.text, threshold: 0, limit: 0 });
  const out = found.map((r) => ({ item: r.obj, score: r.score + boost(r.obj), positions: r.indexes }));
  out.sort((a, b) => b.score - a.score);
  return limit ? out.slice(0, limit) : out;
}

/** The items that go by other words: every word of `query` starts one of theirs. Two letters at least. */
export function wordFind<T>(query: string, items: readonly T[], words: (item: T) => string | undefined): T[] {
  const asked = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (query.trim().length < 2) return [];
  return items.filter((item) => {
    const own = words(item)?.toLowerCase().split(/\s+/);
    return !!own && asked.every((a) => own.some((w) => w.startsWith(a)));
  });
}

export interface Part {
  text: string;
  /** A run of matched letters. */
  hit: boolean;
}

/** `text` cut into runs of matched and unmatched letters, for bold highlights. */
export function parts(text: string, positions: readonly number[]): Part[] {
  const hits = new Set(positions);
  const out: Part[] = [];
  for (let i = 0; i < text.length; i++) {
    const hit = hits.has(i);
    const last = out[out.length - 1];
    if (last && last.hit === hit) last.text += text[i];
    else out.push({ text: text[i], hit });
  }
  return out;
}
