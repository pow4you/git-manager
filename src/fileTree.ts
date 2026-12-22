// The rows of a file tree, worked out from a flat list of changed files. Folders with a single
// subfolder and no files are joined ("src/components"); folders carry every file below them, for
// their line count and staging checkbox.
import type { LineCount } from "./api";

export type Check = "none" | "partial" | "all";

export interface TreeFile {
  path: string;
  /** Status letter: A, M, D, R, C, T, U, ?. */
  status: string;
  statusTitle?: string;
  lines: LineCount | null;
  /** Tooltip, e.g. "old -> new" for renames. */
  title?: string;
  /** Staging state when the tree is checkable. */
  check?: Check;
  /** The file cannot be opened (deleted). */
  noOpen?: boolean;
}

// `parents` lists the folder keys a row sits in, outermost first: one indent guide each.
export type FolderRow = { kind: "folder"; key: string; label: string; parents: string[]; files: TreeFile[] };
export type FileRow = { kind: "file"; key: string; label: string; parents: string[]; file: TreeFile };
export type TreeRow = FolderRow | FileRow;

interface Folder {
  name: string;
  path: string;
  folders: Map<string, Folder>;
  files: TreeFile[];
}

const names = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
const byName = (a: string, b: string) => names.compare(a, b);

function allFiles(dir: Folder): TreeFile[] {
  return [...dir.files, ...[...dir.folders.values()].flatMap(allFiles)];
}

/** The rows to show, folders first and by name; the contents of collapsed folders are left out. */
export function treeRows(files: TreeFile[], collapsed: ReadonlySet<string>): TreeRow[] {
  const top: Folder = { name: "", path: "", folders: new Map(), files: [] };
  for (const f of files) {
    let dir = top;
    for (const name of f.path.split("/").slice(0, -1)) {
      let next = dir.folders.get(name);
      if (!next) {
        next = { name, path: dir.path ? `${dir.path}/${name}` : name, folders: new Map(), files: [] };
        dir.folders.set(name, next);
      }
      dir = next;
    }
    dir.files.push(f);
  }

  const out: TreeRow[] = [];
  const walk = (dir: Folder, parents: string[]) => {
    for (const sub of [...dir.folders.values()].sort((a, b) => byName(a.name, b.name))) {
      // Join chains of folders that only hold one folder.
      let node = sub;
      let label = sub.name;
      while (node.files.length === 0 && node.folders.size === 1) {
        node = [...node.folders.values()][0];
        label += `/${node.name}`;
      }
      out.push({ kind: "folder", key: node.path, label, parents, files: allFiles(node) });
      if (!collapsed.has(node.path)) walk(node, [...parents, node.path]);
    }
    for (const f of [...dir.files].sort((a, b) => byName(a.path, b.path))) {
      out.push({ kind: "file", key: f.path, label: f.path.split("/").pop() ?? f.path, parents, file: f });
    }
  };
  walk(top, []);
  return out;
}

/** The line counts of files added up; binary when all of them are binary, null when none is known. */
export function sumLines(files: TreeFile[]): LineCount | null {
  let any = false;
  const total: LineCount = { added: 0, deleted: 0, binary: false, capped: false };
  for (const f of files) {
    if (!f.lines || f.lines.binary) continue;
    any = true;
    total.added += f.lines.added;
    total.deleted += f.lines.deleted;
    total.capped ||= f.lines.capped;
  }
  if (any) return total;
  return files.length && files.every((f) => f.lines?.binary) ? { ...total, binary: true } : null;
}

/** The staging state of several files together. */
export function checkOf(files: TreeFile[]): Check {
  if (files.every((f) => f.check === "all")) return "all";
  if (files.every((f) => (f.check ?? "none") === "none")) return "none";
  return "partial";
}
