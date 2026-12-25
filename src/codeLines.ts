import type { Token } from "./highlight";
import { languageFor, tokenize } from "./highlight";

// The lines of a piece of code or a diff, ready to be shown by components/diff/CodeLines.vue, read
// from the forms the backend sends them in.

export interface CodeLine {
  /** Added, removed, unchanged, a line to point at ("!"), or a line about the diff (null). */
  kind: "+" | "-" | " " | "!" | null;
  text: string;
  /** What stands before the text, when it is not `kind`. */
  sign?: string;
  oldNo?: number | null;
  newNo?: number | null;
  /** The file it is in, for its colours. */
  path?: string | null;
}

const lines = (text: string) => text.replace(/\n$/, "").split("\n");
const HUNK = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;

/** A patch as git writes it, of one or more files, or (`path`) the hunks of one file. */
export function patchLines(patch: string | string[], path: string | null = null): CodeLine[] {
  let file = path;
  let [oldNo, newNo] = [0, 0];
  // Lines still to come in the hunk: a removed "-- x" looks like a head otherwise.
  let [olds, news] = [0, 0];
  return (typeof patch === "string" ? lines(patch) : patch).map((line): CodeLine => {
    const [sign, text] = [line[0] ?? " ", line.slice(1)];
    if (olds > 0 || news > 0) {
      if (sign === "+") return news--, { kind: "+", text, newNo: newNo++, path: file };
      if (sign === "-") return olds--, { kind: "-", text, oldNo: oldNo++, path: file };
      if (sign === " ") return olds--, news--, { kind: " ", text, oldNo: oldNo++, newNo: newNo++, path: file };
    }
    const hunk = HUNK.exec(line);
    if (hunk) {
      [oldNo, olds, newNo, news] = [Number(hunk[1]), Number(hunk[2] ?? 1), Number(hunk[3]), Number(hunk[4] ?? 1)];
    } else {
      const name = /^(?:\+\+\+ b|--- a)\/(.*?)\t?$/.exec(line);
      if (name) file = name[1];
    }
    return { kind: null, text: line };
  });
}

/** The difference between two patches (`git range-diff`): the first character says which of the two
 * has a line, the second what the line does in it. */
export function patchesLines(diff: string): CodeLine[] {
  let file: string | null = null;
  return lines(diff).map((line): CodeLine => {
    const [outer, inner] = [line[0] ?? " ", line.slice(1)];
    const head = /^@@ (.*)$/.exec(outer === "@" ? line : inner) ?? /^ ?## (.*) ##$/.exec(inner);
    if (head) {
      file = head[1].replace(/: .*$/, "").replace(/ \([^)]*\)$/, "").split(" => ").pop() ?? null;
      return outer === "+" || outer === "-" ? { kind: outer, text: inner } : { kind: null, text: line.trim() };
    }
    const kind = outer === "+" || outer === "-" ? outer : " ";
    // A message has no signs of its own.
    if (!file || !languageFor(file)) return { kind, text: inner };
    if (!" +-".includes(inner[0] ?? " ")) return { kind, text: inner, path: file };
    return { kind, sign: `${outer}${inner[0] ?? " "}`, text: inner.slice(1), path: file };
  });
}

/** The colours of lines, by index. Each stretch of one file is read side by side, the old lines and
 * the new, so that the grammar sees them in their order. */
export async function colourLines(all: CodeLine[]): Promise<Map<number, Token[]>> {
  const out = new Map<number, Token[]>();
  for (let start = 0; start < all.length; ) {
    const path = all[start].kind === null ? null : all[start].path;
    let end = start + 1;
    while (end < all.length && all[end].kind !== null && all[end].path === path) end++;
    const lang = path ? languageFor(path) : null;
    if (lang) {
      const stretch = Array.from({ length: end - start }, (_, i) => start + i);
      for (const other of ["+", "-"]) {
        const side = stretch.filter((i) => all[i].kind !== other);
        const found = await tokenize(side.map((i) => all[i].text), lang);
        // The new side comes last: unchanged lines take its colours.
        side.forEach((i, n) => found?.lines[n] && out.set(i, found.lines[n]));
      }
    }
    start = end;
  }
  return out;
}
