/** A strip on the left edge: solid for an added line, hatched for a removed one, so the two differ
 * by more than colour. The hatching has four stripes per line height (measured across the stripes:
 * the height / 4 / √2), so each line's picks up where the one above left off. */
const STRIP = "before:absolute before:inset-y-0 before:left-0 before:w-3";
const ADDED = `${STRIP} before:bg-ok`;
const REMOVED = `${STRIP} before:[--stripe:calc(var(--h-line)/4/1.41421356/2)] before:bg-[repeating-linear-gradient(-45deg,var(--danger)_0_var(--stripe),transparent_var(--stripe)_calc(var(--stripe)*2))]`;

/** How a changed line looks in every diff: --line-bg behind all of it, --word-bg behind the words
 * that changed (see CodeText), and the strip (`strip`, on the element at the left edge). */
export const LINE_KINDS: Record<string, { line: string; strip: string }> = {
  "+": { line: "add [--line-bg:var(--diff-add)] [--word-bg:var(--diff-add-word)] bg-(--line-bg)", strip: ADDED },
  "-": { line: "del [--line-bg:var(--diff-del)] [--word-bg:var(--diff-del-word)] bg-(--line-bg)", strip: REMOVED },
  "!": { line: "[--line-bg:var(--diff-del)] [--word-bg:var(--diff-del-word)] bg-(--line-bg)", strip: "" },
};
