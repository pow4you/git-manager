// Dev only: a copy of the backend's lane layout (src-tauri/src/services/history/graph.rs: Layout, fold,
// insert_above), so the mock can show folded merges, stash rows and other worktrees like the real app.
import type { RefLabel, Row, Segment } from "../api";

type Lane = { hash: string; dotted: boolean } | null;

export interface MockCommit {
  hash: string;
  parents: string[];
  author: string;
  email: string;
  time: number;
  subject: string;
  hasBody: boolean;
  refs: RefLabel[];
  stash: Row["stash"];
  worktree?: Row["worktree"];
}

/** Commits hidden by each folded merge, by index (see `fold` in graph.rs). */
export function fold(commits: MockCommit[], folded: Set<string>): Map<number, number[]> {
  const index = new Map(commits.map((c, i) => [c.hash, i]));
  const ancestors = (from: string[]) => {
    const seen = new Array<boolean>(commits.length).fill(false);
    const stack = from.map((h) => index.get(h)).filter((i): i is number => i !== undefined);
    while (stack.length) {
      const i = stack.pop()!;
      if (seen[i]) continue;
      seen[i] = true;
      for (const p of commits[i].parents) {
        const j = index.get(p);
        if (j !== undefined) stack.push(j);
      }
    }
    return seen;
  };
  const hiddenBy = new Array<number | null>(commits.length).fill(null);
  commits.forEach((c, m) => {
    if (c.parents.length < 2 || !folded.has(c.hash) || hiddenBy[m] !== null) return;
    const base = ancestors([c.parents[0]]);
    ancestors(c.parents.slice(1)).forEach((inside, i) => {
      if (inside && !base[i] && hiddenBy[i] === null) hiddenBy[i] = m;
    });
  });
  commits.forEach((c, i) => {
    if (hiddenBy[i] !== null) return;
    c.parents.forEach((p, n) => {
      if (folded.has(c.hash) && n > 0) return;
      const j = index.get(p);
      if (j !== undefined) hiddenBy[j] = null;
    });
  });
  const out = new Map<number, number[]>();
  hiddenBy.forEach((m, i) => {
    if (m !== null) out.set(m, [...(out.get(m) ?? []), i]);
  });
  return out;
}

/** Lays out the commits in order, column 0 kept for `trunk` (see `Layout` in graph.rs). */
export function layout(commits: MockCommit[], trunkTip: string | null, foldedCount: Map<string, number>): Row[] {
  let lanes: Lane[] = [];
  let trunk = trunkTip;
  const waits = (i: number, h: string) => lanes[i]?.hash === h;
  const free = (except: number) => {
    if (trunk && !lanes.length) lanes.push(null);
    const i = lanes.findIndex((l, k) => l === null && k !== except && !(trunk && k === 0));
    if (i >= 0) return i;
    lanes.push(null);
    return lanes.length - 1;
  };
  return commits.map((c) => {
    const folded = foldedCount.get(c.hash) ?? null;
    const parents = folded !== null ? c.parents.slice(0, 1) : c.parents;
    const dotted = !!c.stash || !!c.worktree;
    const targets = lanes.map((_, i) => i).filter((i) => waits(i, c.hash));
    const trunkFree = !lanes[0];
    const takesTrunk = trunk === c.hash || (c.hash === "worktree" && trunkFree && parents[0] === trunk);
    if (trunk === c.hash) trunk = null;
    let col: number;
    if (takesTrunk) {
      if (!lanes.length) lanes.push(null);
      col = 0;
    } else col = targets[0] ?? free(-1);
    const top: Segment[] = [];
    const dottedTop: number[] = [];
    lanes.forEach((l, i) => {
      if (!l) return;
      top.push(l.hash === c.hash ? [i, col] : [i, i]);
      if (l.dotted) dottedTop.push(i);
    });
    for (const t of targets) lanes[t] = null;
    const bottom: Segment[] = [];
    const dottedBottom: number[] = [];
    lanes.forEach((l, i) => {
      if (!l) return;
      bottom.push([i, i]);
      if (l.dotted) dottedBottom.push(i);
    });
    parents.forEach((p, n) => {
      let lane: number;
      const waiting = lanes.findIndex((_, j) => waits(j, p));
      if (n === 0) {
        while (lanes.length <= col) lanes.push(null);
        lanes[col] = { hash: p, dotted };
        lane = col;
      } else if (waiting >= 0) lane = waiting;
      else {
        lane = free(col);
        lanes[lane] = { hash: p, dotted: false };
      }
      if (!bottom.some(([a, b]) => a === col && b === lane)) bottom.push([col, lane]);
      if (dotted && !dottedBottom.includes(lane)) dottedBottom.push(lane);
    });
    while (lanes.length && lanes[lanes.length - 1] === null) lanes = lanes.slice(0, -1);
    return { ...c, col, top, bottom, dottedTop, dottedBottom, folded };
  });
}
