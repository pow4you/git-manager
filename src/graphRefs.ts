// How a graph row's branch and tag labels become bubbles (Fork): a remote branch on the same
// commit as its local one is not a second label but a host mark on the local bubble.
import type { RefLabel } from "./api";

export interface Bubble {
  /** The label the bubble stands for: menus, drags and checkouts go to it. */
  label: RefLabel;
  /** What the bubble shows: the branch name, the remote name for a remote-only branch. */
  text: string;
  kind: "head" | "local" | "remote" | "tag";
  /** The remote branch at the same commit (`origin/main`), shown as a host mark. */
  remote: string | null;
}

/** Remote `origin/feature` tracks local `feature`: the part after the first slash. */
const branchOf = (remote: string) => remote.slice(remote.indexOf("/") + 1);

export function bubbles(refs: RefLabel[]): Bubble[] {
  const locals = new Set(refs.filter((r) => r.kind === "local" || r.kind === "head").map((r) => r.name));
  const paired = new Map<string, string>();
  for (const r of refs) {
    if (r.kind !== "remote") continue;
    const local = branchOf(r.name);
    if (locals.has(local) && !paired.has(local)) paired.set(local, r.name);
  }
  const used = new Set(paired.values());
  const out: Bubble[] = [];
  for (const r of refs) {
    if (r.kind === "remote" && used.has(r.name)) continue;
    if (r.kind === "remote" && r.name.endsWith("/HEAD")) continue;
    const kind = r.kind === "head" || r.kind === "local" || r.kind === "remote" ? r.kind : "tag";
    out.push({ label: r, text: r.name, kind, remote: paired.get(r.name) ?? null });
  }
  return out;
}
