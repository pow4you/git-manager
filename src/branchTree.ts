// Branches as a tree for the sidebar. Branches nest under their parent branch, to any depth, like
// folders; a folded parent hides what is under it. Among the branches of one level, names with
// slashes go into folders, as in WebStorm: `feat/search` shows as `search` in the folder `feat`. A
// branch in the same folder as its parent is in that folder already: under `stack/one`, `stack/two`
// is only `two`, or a stack would open its folder again at every step.
import type { Branch } from "./api";

export interface BranchTreeRow {
  kind: "branch";
  key: string;
  b: Branch;
  depth: number;
  /** How many branches are under it (parent branches), at any depth. */
  under: number;
  /** The name inside its folder: `search` for `feat/search`. */
  label: string;
}

export interface FolderTreeRow {
  kind: "folder";
  key: string;
  /** `feat` for `feat/search`. */
  label: string;
  /** The full folder path, for the tooltip. */
  path: string;
  depth: number;
  /** Branches inside, at any depth. */
  count: number;
  open: boolean;
}

export type TreeRow = BranchTreeRow | FolderTreeRow;

/** A level of folders. */
interface Dir {
  dirs: Map<string, Dir>;
  leaves: { b: Branch; label: string }[];
}

/**
 * The branches of one section as rows. `parents` nests children under their parent branch
 * (a parent in another section does not count); pass `{}` for no nesting. `folded` holds the
 * folded branch names and folder keys; `scope` keeps folder keys apart between sections.
 * With `compare`, branches of a level are in that order and each folder sits where its first
 * branch would; without it, folders come first by name and branches keep the order of `list`.
 */
export function branchTree(
  list: Branch[],
  scope: string,
  parents: Record<string, string>,
  folded: ReadonlySet<string>,
  compare?: (a: Branch, b: Branch) => number,
): TreeRow[] {
  const names = new Set(list.map((b) => b.branch));
  const kids = new Map<string, Branch[]>();
  const roots: Branch[] = [];
  for (const b of list) {
    const p = parents[b.branch];
    if (p && names.has(p)) kids.set(p, [...(kids.get(p) ?? []), b]);
    else roots.push(b);
  }
  const count = (name: string, seen: Set<string>): number =>
    (kids.get(name) ?? []).reduce((n, k) => (seen.has(k.branch) ? n : (seen.add(k.branch), n + 1 + count(k.branch, seen))), 0);
  const out: TreeRow[] = [];
  const seen = new Set<string>();

  const level = (siblings: Branch[], depth: number, under: string) => {
    const root: Dir = { dirs: new Map(), leaves: [] };
    for (const b of compare ? [...siblings].sort(compare) : siblings) {
      if (seen.has(b.branch)) continue;
      const parts = b.branch.split("/");
      if (under && folderOf(b.branch) === folderOf(under)) parts.splice(0, parts.length - 1);
      let d = root;
      for (const part of parts.slice(0, -1)) {
        if (!d.dirs.has(part)) d.dirs.set(part, { dirs: new Map(), leaves: [] });
        d = d.dirs.get(part)!;
      }
      d.leaves.push({ b, label: parts[parts.length - 1] });
    }
    const inside = (d: Dir): number =>
      [...d.dirs.values()].reduce((n, x) => n + inside(x), 0) +
      d.leaves.reduce((n, l) => n + 1 + count(l.b.branch, new Set([l.b.branch])), 0);
    /** The branch a folder sorts by: the first in `compare` order, at any depth. */
    const first = (d: Dir): Branch | undefined =>
      [d.leaves[0]?.b, ...[...d.dirs.values()].map(first)]
        .filter((b): b is Branch => !!b)
        .sort(compare)[0];
    const show = (d: Dir, depth: number, path: string) => {
      const folder = (name: string, sub: Dir) => {
        const full = `${path}${name}`;
        const key = `dir:${scope}:${under}:${full}`;
        const open = !folded.has(key);
        out.push({ kind: "folder", key, label: name, path: full, depth, count: inside(sub), open });
        if (open) show(sub, depth + 1, `${full}/`);
        else markSeen(sub);
      };
      const dirs = [...d.dirs.entries()].sort(([a], [b]) => a.localeCompare(b));
      if (!compare) {
        for (const [name, sub] of dirs) folder(name, sub);
        for (const { b, label } of d.leaves) branch(b, label, depth);
        return;
      }
      type Entry = { at: Branch; show: () => void };
      const entries: Entry[] = [
        ...dirs.map(([name, sub]) => ({ at: first(sub)!, show: () => folder(name, sub) })),
        ...d.leaves.map(({ b, label }) => ({ at: b, show: () => branch(b, label, depth) })),
      ];
      entries.sort((x, y) => compare(x.at, y.at));
      for (const e of entries) e.show();
    };
    const markSeen = (d: Dir) => {
      d.dirs.forEach(markSeen);
      for (const l of d.leaves) hideTree(l.b.branch, true);
    };
    show(root, depth, "");
  };
  const hideTree = (name: string, self: boolean) => {
    if (self) seen.add(name);
    for (const k of kids.get(name) ?? []) if (!seen.has(k.branch)) hideTree(k.branch, true);
  };
  const branch = (b: Branch, label: string, depth: number) => {
    if (seen.has(b.branch)) return;
    seen.add(b.branch);
    out.push({ kind: "branch", key: b.fullRef, b, depth, under: count(b.branch, new Set([b.branch])), label });
    if (folded.has(b.branch)) hideTree(b.branch, false);
    else level(kids.get(b.branch) ?? [], depth + 1, b.branch);
  };
  level(roots, 0, "");
  // A loop in the stored parents: what is left shows at the top.
  level(list.filter((b) => !seen.has(b.branch)), 0, "");
  return out;
}

/** `feat` for `feat/search`, "" at the top level. */
const folderOf = (branch: string) => branch.slice(0, Math.max(0, branch.lastIndexOf("/")));

/** Whether any row can fold, so rows without a toggle keep a space for one. */
export const hasFolds = (rows: TreeRow[]) => rows.some((r) => r.kind === "folder" || r.under > 0);

/** Where a local branch goes when dropped into `folder` ("" is the top level): its last name part
 * under the folder, so `M25` into `claude` is `claude/M25` and `feat/x` out to the top is `x`. */
export function nameInFolder(branch: string, folder: string): string {
  const leaf = branch.slice(branch.lastIndexOf("/") + 1);
  return folder ? `${folder}/${leaf}` : leaf;
}
