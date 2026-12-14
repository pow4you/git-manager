import type { InjectionKey } from "vue";
import { inject } from "vue";
import type { TreeFile } from "@/fileTree";

/** What every row of a FileTree reads, and what it reports back to the tree. */
export interface TreeContext {
  readonly selected: string | null;
  readonly checkable: boolean;
  readonly openable: boolean;
  readonly busy: boolean;
  readonly collapsed: ReadonlySet<string>;
  select(path: string): void;
  /** Stages the files, or unstages them when all are staged. */
  toggle(files: TreeFile[]): void;
  open(path: string): void;
  toggleFolder(path: string): void;
}

export const TREE: InjectionKey<TreeContext> = Symbol("fileTree");

/** The tree the row sits in. */
export function useTree(): TreeContext {
  const tree = inject(TREE);
  if (!tree) throw new Error("useTree outside a FileTree");
  return tree;
}

/** Which guide lines of a row at `parents` lead to the selected file. */
export function litGuides(tree: TreeContext, parents: readonly string[]): boolean[] {
  return parents.map((p) => !!tree.selected?.startsWith(`${p}/`));
}
