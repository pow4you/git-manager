// Which commits belong to a branch, for dimming the rest of the graph while it is hovered
// (GitKraken): what its tip has that the default branch does not; for the default branch itself,
// its first-parent line.
import type { Row } from "./api";

export function branchCommits(rows: Row[], tip: string, defaultTip: string | null): Set<string> {
  const byHash = new Map(rows.map((r) => [r.hash, r]));
  const walk = (from: string, firstParentOnly: boolean) => {
    const seen = new Set<string>();
    const stack = [from];
    while (stack.length) {
      const h = stack.pop()!;
      const row = byHash.get(h);
      if (!row || seen.has(h)) continue;
      seen.add(h);
      // A folded merge stands for the commits it hides; stash rows are not part of a branch.
      const parents = firstParentOnly || row.folded !== null ? row.parents.slice(0, 1) : row.parents;
      stack.push(...parents);
    }
    return seen;
  };
  if (!defaultTip || tip === defaultTip) return walk(tip, true);
  const base = walk(defaultTip, false);
  const own = walk(tip, false);
  for (const h of base) own.delete(h);
  // A branch with nothing of its own (merged) still shows its tip.
  if (!own.size) own.add(tip);
  return own;
}
