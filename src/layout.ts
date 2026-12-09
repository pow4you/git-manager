// Branch layouts (M16): the roles of a repository's long-lived branches, worked out from its
// settings, its branches and today's date. Period branches (day/2026-12-09, week/2026-W50,
// sprint/3) are named from the local date, which is why this lives in the frontend.
import type { BranchInfo, BranchLayout, LayoutKind, RepoBranching, Settings } from "./api";

export type Role = "production" | "testing" | "integration" | "work" | "feature";
export type PeriodKind = "day" | "week" | "sprint";

export interface Roles {
  kind: Exclude<LayoutKind, "">;
  integration: string | null;
  testing: string | null;
  production: string | null;
  period: PeriodKind | null;
  /** This period's branch, e.g. `day/2026-12-09`. */
  currentPeriod: string | null;
  /** This period's branch exists locally. */
  hasCurrentPeriod: boolean;
  /** Local period branches whose period is over and that the default branch does not contain. */
  ended: string[];
  /** Branches that should not get direct commits. */
  protected: Set<string>;
  /** Where new branches start and merge: this period's branch when it exists, else integration. */
  startFrom: string | null;
  roleOf: (branch: string) => Role;
}

export const EMPTY_LAYOUT: BranchLayout = {
  kind: "",
  integration: "",
  testing: "",
  production: "",
  period: "",
  sprintDays: 0,
  sprintStart: "",
};

export const EMPTY_BRANCHING: RepoBranching = { defaultBranch: "", pattern: "", words: 0, layout: EMPTY_LAYOUT };

/** Paths compare like the backend does: slashes either way, case-insensitive on Windows. */
function samePath(a: string, b: string): boolean {
  const norm = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "");
  const windows = /^[a-zA-Z]:/.test(a) || /^[a-zA-Z]:/.test(b);
  return windows ? norm(a).toLowerCase() === norm(b).toLowerCase() : norm(a) === norm(b);
}

function keyFor(settings: Settings, repo: string): string {
  return Object.keys(settings.repoBranching ?? {}).find((k) => samePath(k, repo)) ?? repo;
}

export function branchingFor(settings: Settings, repo: string): RepoBranching {
  const own = settings.repoBranching?.[keyFor(settings, repo)];
  return { ...EMPTY_BRANCHING, ...own, layout: { ...EMPTY_LAYOUT, ...own?.layout } };
}

/** Settings with this repository's branching rules replaced. */
export function withBranching(settings: Settings, repo: string, b: RepoBranching): Settings {
  return { ...settings, repoBranching: { ...(settings.repoBranching ?? {}), [keyFor(settings, repo)]: b } };
}

function ymd(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** ISO 8601 week-numbering year and week of a local date. */
export function isoWeek(d: Date): [number, number] {
  const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  t.setUTCDate(t.getUTCDate() + 4 - (t.getUTCDay() || 7));
  const yearStart = Date.UTC(t.getUTCFullYear(), 0, 1);
  return [t.getUTCFullYear(), Math.ceil(((t.getTime() - yearStart) / 86400000 + 1) / 7)];
}

function mondayOf(d: Date): Date {
  const m = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  m.setDate(m.getDate() - ((m.getDay() + 6) % 7));
  return m;
}

/** The branch name of the period that contains `d`. */
export function periodName(period: PeriodKind, layout: BranchLayout, d: Date): string {
  if (period === "day") return `day/${ymd(d)}`;
  if (period === "week") {
    const [y, w] = isoWeek(d);
    return `week/${y}-W${String(w).padStart(2, "0")}`;
  }
  const days = layout.sprintDays || 14;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(layout.sprintStart);
  const start = m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : new Date(d.getFullYear(), 0, 1);
  const today = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const elapsed = Math.round((today.getTime() - start.getTime()) / 86400000);
  return `sprint/${Math.max(1, Math.floor(elapsed / days) + 1)}`;
}

/** The layout with a period chosen; a sprint gets 14 days from this week's Monday unless set. */
export function withPeriod(current: BranchLayout, period: BranchLayout["period"], today = new Date()): BranchLayout {
  if (period !== "sprint") return { ...current, period };
  return {
    ...current,
    period,
    sprintDays: current.sprintDays || 14,
    sprintStart: current.sprintStart || ymd(mondayOf(today)),
  };
}

/** The fields a preset fills in when it is chosen. */
export function preset(kind: LayoutKind, current: BranchLayout, today = new Date()): BranchLayout {
  switch (kind) {
    case "":
      return { ...EMPTY_LAYOUT };
    case "simple":
      return { ...EMPTY_LAYOUT, kind, integration: current.integration };
    case "environments":
      return { ...EMPTY_LAYOUT, kind, integration: current.integration, testing: "testing", production: "deploy/prod" };
    case "timeboxed":
      return {
        ...EMPTY_LAYOUT,
        kind,
        integration: current.integration,
        period: "day",
        sprintDays: 14,
        sprintStart: ymd(mondayOf(today)),
      };
    case "custom":
      return { ...current, kind };
  }
}

/** The roles of the branches under a layout; `null` when the repository has none. */
export function resolveRoles(b: RepoBranching, info: BranchInfo, today = new Date()): Roles | null {
  const l = b.layout;
  if (!l.kind) return null;
  const kind = l.kind;
  const integration = l.integration || info.defaultBranch;
  const envs = kind === "environments" || kind === "custom";
  const testing = envs ? l.testing || (kind === "environments" ? "testing" : "") || null : null;
  const production = envs ? l.production || (kind === "environments" ? "deploy/prod" : "") || null : null;
  const period: PeriodKind | null =
    kind === "timeboxed" ? (l.period || "day") as PeriodKind : kind === "custom" && l.period ? l.period : null;
  const currentPeriod = period ? periodName(period, l, today) : null;
  const locals = info.branches.filter((x) => x.kind === "local");
  const isPeriod = (n: string) => !!period && n.startsWith(`${period}/`);
  const hasCurrentPeriod = !!currentPeriod && locals.some((x) => x.branch === currentPeriod);
  const ended = locals.filter((x) => isPeriod(x.branch) && x.branch !== currentPeriod && !x.merged).map((x) => x.branch);
  const prot = new Set<string>();
  for (const n of [integration, testing, production, currentPeriod]) if (n) prot.add(n);
  for (const x of locals) if (isPeriod(x.branch)) prot.add(x.branch);
  const roleOf = (n: string): Role => {
    if (n === production) return "production";
    if (n === testing) return "testing";
    if (n === integration) return "integration";
    if (isPeriod(n)) return "work";
    return "feature";
  };
  return {
    kind,
    integration,
    testing,
    production,
    period,
    currentPeriod,
    hasCurrentPeriod,
    ended,
    protected: prot,
    startFrom: hasCurrentPeriod ? currentPeriod : integration,
    roleOf,
  };
}
