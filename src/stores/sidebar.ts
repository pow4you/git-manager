import { defineStore } from "pinia";
import { computed } from "vue";
import type { Branch } from "@/api";
import { branchTree, hasFolds } from "@/branchTree";
import type { TreeRow } from "@/branchTree";
import type { Role } from "@/layout";
import { usePersisted } from "@/persisted";
import { useBranchesStore } from "./branches";
import { useRepoStore } from "./repo";

export interface LocalSectionData {
  /** The layout role of its branches; null for the one "Local" list without a layout. */
  role: Role | null;
  branches: Branch[];
  rows: TreeRow[];
  /** Some row can fold, so the others keep a space for the toggle. */
  nested: boolean;
}

export interface RemoteSectionData {
  remote: string;
  rows: TreeRow[];
  nested: boolean;
}

const ORDER: Role[] = ["production", "testing", "integration", "work", "feature"];

/** The branch tree of the sidebar: its sections, rows and folded parents and folders. */
export const useSidebarStore = defineStore("sidebar", () => {
  const repo = useRepoStore();
  const order = useBranchesStore();

  /** Folded parent branches and folder keys. */
  const foldedList = usePersisted<string[]>("folded-branches", []);
  const folded = computed(() => new Set(foldedList.value));
  function toggleFold(key: string) {
    const next = new Set(folded.value);
    if (!next.delete(key)) next.add(key);
    foldedList.value = [...next];
  }

  const local = computed(() => repo.branchInfo?.branches.filter((b) => b.kind === "local") ?? []);

  /** Local branches by role under a layout, else one "Local" list. */
  const localSections = computed<LocalSectionData[]>(() => {
    const parents = repo.branchInfo?.parents ?? {};
    const withRows = (role: Role | null, branches: Branch[]): LocalSectionData => {
      const rows = branchTree(branches, `local:${role ?? ""}`, parents, folded.value, order.compare);
      return { role, branches, rows, nested: hasFolds(rows) };
    };
    const r = repo.roles;
    if (!r) return [withRows(null, local.value)];
    return ORDER.map((role) => ({ role, branches: local.value.filter((b) => r.roleOf(b.branch) === role) }))
      .filter((s) => s.branches.length || (s.role === "work" && r.period) || s.role === "feature")
      .map((s) => withRows(s.role, s.branches));
  });

  /** Remote branches, one section per remote. */
  const remoteSections = computed<RemoteSectionData[]>(() => {
    const groups = new Map<string, Branch[]>();
    for (const b of repo.branchInfo?.branches ?? []) {
      if (b.kind !== "remote" || !b.remote) continue;
      if (!groups.has(b.remote)) groups.set(b.remote, []);
      groups.get(b.remote)!.push(b);
    }
    return [...groups.entries()].map(([remote, list]) => {
      const rows = branchTree(list, `remote:${remote}`, {}, folded.value, order.compare);
      return { remote, rows, nested: hasFolds(rows) };
    });
  });

  return { folded, toggleFold, localSections, remoteSections };
});
