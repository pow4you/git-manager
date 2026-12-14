// The clone dialog's options: what the user picks, the `git clone` flags it means (the same
// flags as `cloning::Options::args` in the backend, which builds the real command), and the
// one-line summary on the folded Options part.
import type { CloneOptions } from "./api";

export interface CloneChoices {
  history: "all" | "depth" | "since";
  /** Commits to keep when `history` is "depth". */
  depth: number;
  /** `YYYY-MM-DD` when `history` is "since". */
  since: string;
  files: "all" | "needed";
  branches: "all" | "one";
  branch: string;
  folders: "all" | "pick";
  submodules: boolean;
}

/** `YYYY-MM-DD` of a local date. */
export const isoDay = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** Everything, as plain `git clone`; the history fields start at 50 commits and a year ago. */
export function everything(today = new Date()): CloneChoices {
  const yearAgo = new Date(today);
  yearAgo.setFullYear(today.getFullYear() - 1);
  return { history: "all", depth: 50, since: isoDay(yearAgo), files: "all", branches: "all", branch: "", folders: "all", submodules: false };
}

/** What the backend gets. */
export function toOptions(c: CloneChoices): CloneOptions {
  return {
    depth: c.history === "depth" ? Math.max(1, Math.floor(c.depth) || 1) : null,
    since: c.history === "since" ? c.since : null,
    blobless: c.files === "needed",
    branch: c.branches === "one" && c.branch ? c.branch : null,
    sparse: c.folders === "pick",
    submodules: c.submodules,
  };
}

/** The `git clone` flags of these options, as the backend builds them. */
export function cloneFlags(o: CloneOptions): string[] {
  const out: string[] = [];
  const limited = o.depth != null || o.since != null;
  if (o.depth != null) out.push(`--depth=${o.depth}`);
  else if (o.since != null) out.push(`--shallow-since=${o.since}`);
  if (o.blobless) out.push("--filter=blob:none");
  if (o.branch) out.push("--single-branch", "--branch", o.branch);
  else if (limited) out.push("--no-single-branch");
  if (o.sparse) out.push("--sparse");
  if (o.submodules) {
    out.push("--recurse-submodules");
    if (limited) out.push("--shallow-submodules");
    if (o.blobless) out.push("--also-filter-submodules");
  }
  return out;
}

/** The command shown under the dialog. */
export function cloneCommand(url: string, folder: string, o: CloneOptions): string {
  return ["git clone --progress", ...cloneFlags(o), url, folder].filter(Boolean).join(" ");
}

/** Whether the clone holds the whole repository. */
export const isEverything = (o: CloneOptions) => cloneFlags(o).length === 0;

/** A size in bytes the way people read it: "840 KB", "1.2 GB". */
export function formatSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let n = bytes;
  let i = 0;
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000;
    i++;
  }
  return `${i && n < 10 ? n.toFixed(1) : Math.round(n)} ${units[i]}`;
}

/** The clone phase a `git clone --progress` line belongs to, for the steps under the bar. */
export type ClonePhase = "connect" | "receive" | "resolve" | "checkout";

export function phaseOf(gitPhase: string): ClonePhase {
  if (gitPhase.startsWith("Receiving")) return "receive";
  if (gitPhase.startsWith("Resolving")) return "resolve";
  if (gitPhase.startsWith("Updating files") || gitPhase.startsWith("Checking out")) return "checkout";
  return "connect";
}
