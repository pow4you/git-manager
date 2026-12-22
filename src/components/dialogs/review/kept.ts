// Part of the review sheet: its board as it is kept while the sheet is closed, and finding a kept
// commit again when the changes are no longer the same.
import type { Block, CommitPlan } from "@/api";
import type { Card, Group, LaneState } from "./review";

/** `lines` null: all of the block's lines, as for nearly every card. */
type KeptCard = Omit<Card, "lines"> & { lines: string[] | null };

export interface KeptBoard {
  /** The plan it was made from (`planKey`). The same plan gets the whole board back. */
  plan: string;
  lanes: LaneState[];
  groups: (Omit<Group, "cards"> & { cards: KeptCard[]; about: string[] })[];
  out: KeptCard[];
}

export const planKey = (plan: CommitPlan) => JSON.stringify([plan.units.map((u) => u.id), plan.commits, plan.lanes]);

/** What a commit is about, the most exact first: its blocks, their symbols, their files. */
const aboutOf = (units: Block[]) => [...new Set(units.flatMap((u) => [u.id, `${u.path}#${u.symbol}`, u.path]))];

export function keepBoard(plan: CommitPlan, lanes: LaneState[], groups: Group[], out: Card[]): KeptBoard {
  const units = new Map(plan.units.map((u) => [u.id, u]));
  const card = (c: Card): KeptCard => ({ ...c, lines: c.lines.length === units.get(c.unit)?.lines.length ? null : c.lines });
  return {
    plan: planKey(plan),
    lanes,
    groups: groups.map((g) => ({ ...g, cards: g.cards.map(card), about: aboutOf(g.cards.flatMap((c) => units.get(c.unit) ?? [])) })),
    out: out.map(card),
  };
}

/** The board as it was left; null when the changes or the plan are others now. */
export function sameBoard(kept: KeptBoard, plan: CommitPlan): { lanes: LaneState[]; groups: Group[]; out: Card[] } | null {
  if (kept.plan !== planKey(plan)) return null;
  const units = new Map(plan.units.map((u) => [u.id, u]));
  const card = (c: KeptCard): Card => {
    const u = units.get(c.unit);
    return { ...c, lines: c.lines ?? (!u || u.whole ? [] : u.lines.map((l) => l.id)) };
  };
  return {
    lanes: kept.lanes,
    groups: kept.groups.map(({ about: _, ...g }) => ({ ...g, cards: g.cards.map(card) })),
    out: kept.out.map(card),
  };
}

/** Puts what was typed onto a new plan: each typed message, and each typed branch name, goes to
 * the commit that shares the most with the one it was written for. False when none does. */
export function carryOver(kept: KeptBoard, plan: CommitPlan, lanes: LaneState[], groups: Group[]): boolean {
  const units = new Map(plan.units.map((u) => [u.id, u]));
  const free = new Map(groups.map((g) => [g, new Set(aboutOf(g.cards.flatMap((c) => units.get(c.unit) ?? [])))]));
  let any = false;
  for (const old of kept.groups) {
    const name = kept.lanes.find((l) => l.id === old.lane && l.typed)?.branch;
    if (old.auto && !name) continue;
    let best: Group | null = null;
    let most = 0;
    for (const [g, about] of free) {
      const shared = old.about.filter((a) => about.has(a)).length;
      if (shared > most) [best, most] = [g, shared];
    }
    if (!best) continue;
    free.delete(best);
    if (!old.auto) {
      Object.assign(best, { summary: old.summary, description: old.description, auto: false });
      any = true;
    }
    const lane = lanes.find((l) => l.id === best.lane);
    if (name && lane?.kind === "new") {
      Object.assign(lane, { branch: name, typed: true });
      any = true;
    }
  }
  return any;
}
