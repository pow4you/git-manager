// The timeline as shown: what its moments are called, which of them stand under one day, how the
// branches of a moment differ from now, and the one list of what can come back. No IPC.
import { shortSha } from "@/format";
import type { Archived, BranchThen, Lost, Point } from "@/gateway/undo";
import { t } from "@/i18n";

/** What happened, in a few words. */
export function pointTitle(p: Point): string {
  if (p.kind === "start") return t("dialogs.timeline.kind.start");
  if (p.kind === "work") return p.files ? t("dialogs.timeline.kind.work") : t("dialogs.timeline.kind.workGone");
  if (p.label) return p.label;
  if (p.only) return t("dialogs.timeline.kind.movedOne", { name: p.only });
  if (p.moved) return t("dialogs.timeline.kind.moved", p.moved);
  return t("dialogs.timeline.kind.changed");
}

/** Moments of one day, in the order they came. */
export interface Day<T> {
  /** Unix seconds of its first one. */
  time: number;
  items: T[];
}

/** Splits a list that is sorted by time where the day (on this computer's clock) changes. */
export function byDay<T extends { time: number }>(items: T[]): Day<T>[] {
  const days: Day<T>[] = [];
  let last = "";
  for (const item of items) {
    const day = new Date(item.time * 1000).toDateString();
    if (day !== last) days.push({ time: item.time, items: [] });
    last = day;
    days[days.length - 1].items.push(item);
  }
  return days;
}

export type BranchChange = "gone" | "new" | "moved" | "same";

/** How a branch of then is now: gone, made since, moved, or the same. */
export function branchChange(b: BranchThen): BranchChange {
  if (b.then === b.now) return "same";
  if (!b.now) return "gone";
  return b.then ? "moved" : "new";
}

/** What going back to everything does to the branches, a line for each that is different. */
export function backLines(branches: BranchThen[]): string[] {
  return branches
    .filter((b) => b.then !== b.now)
    .map((b) => {
      if (b.elsewhere) return t("dialogs.timeline.back.stays", { name: b.name });
      const change = branchChange(b);
      return t(`dialogs.timeline.back.${change}`, { name: b.name, hash: shortSha(b.then ?? "") });
    });
}

/** Something that can come back: from the Archive, or lost. */
export type Comeback = {
  key: string;
  name: string;
  /** More about it; empty when the name says it all. */
  detail: string;
  time: number;
} & ({ from: "archive"; kind: Archived["kind"]; item: Archived } | { from: "lost"; kind: Lost["kind"]; item: Lost });

/** The Archive and what is lost as one list, newest first; `replaced`: also older versions of
 * commits that are still on a branch. */
export function comebacks(archived: Archived[], lost: Lost[], replaced: boolean): Comeback[] {
  const kept = archived.map((item): Comeback => ({
    from: "archive",
    kind: item.kind,
    key: item.refName,
    name: item.kind === "detached" ? item.subject : item.name,
    detail: item.kind === "stash" || item.kind === "detached" ? "" : item.subject,
    time: item.time,
    item,
  }));
  const found = lost
    .filter((l) => replaced || !l.replaced)
    .map((item): Comeback => ({
      from: "lost",
      kind: item.kind,
      key: item.hash,
      name: item.subject || shortSha(item.hash),
      detail: item.count > 1 ? t("dialogs.timeline.more", item.count - 1) : "",
      time: item.time,
      item,
    }));
  return [...kept, ...found].sort((a, b) => b.time - a.time);
}
