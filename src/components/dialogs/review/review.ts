import { computed, reactive, ref, watch } from "vue";
import type { Block, BlockLine, CommitPlan, LaneChoice, PlannedCommit, ReviewedPlan } from "@/api";
import { freeName } from "@/branchNames";
import { startDrag, type DropDetail } from "@/drag";
import { t } from "@/i18n";
import { messageText } from "@/message";
import { newest } from "@/newest";
import { defaultWindow, segments, spread } from "@/spread";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { offsetAt, toDateInput } from "@/when";
import { dialogContext, dialogTask } from "../shared/dialogContext";
import { typedText } from "../shared/typedText";
import { type KeptBoard, carryOver, keepBoard, sameBoard } from "./kept";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";
import { errorText, formatWhen } from "@/format";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { formCheck } from "../shared/formCheck";

/** Some or all lines of one block, in one commit. Whole blocks have no line ids. */
export interface Card {
  key: number;
  unit: string;
  lines: string[];
}

export interface Group {
  id: number;
  summary: string;
  description: string;
  cards: Card[];
  /** The message is still the suggested one, so it follows the commit's changes. */
  auto: boolean;
  /** Lane id. */
  lane: number;
}

export interface LaneState {
  id: number;
  branch: string;
  kind: "current" | "existing" | "new";
  start: string | null;
  parent: string | null;
  reason: string;
  /** Its name was typed. */
  typed?: boolean;
}

/** The column of uncommitted changes. */
export const OUT = -1;
/** The checked-out branch's lane. */
export const HERE = 0;
/** A card shows this many lines until it is expanded. */
export const COLLAPSED_LINES = 12;
type Target = number | "new";

/** Kinds of blocks that get a tag on their card. */
export const KINDS = ["dependency", "config", "test", "format", "comment", "docs"] as const;

export const fileName = (path: string) => path.split("/").pop() ?? path;
export const folder = (path: string) => {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i + 1);
};

/**
 * The review sheet: what one click on Commit would do, laid out to check before anything is
 * written: one lane per branch, its commits from left to right, and the blocks of each commit.
 * Confirm writes it all as one undoable step. `splitting`: a commit of a reshape is being redone
 * in parts; every commit stays on the branch then, and the reshape's Abort covers it.
 */
function create(request: DialogRequest<"review">) {
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const plan = request.plan as CommitPlan;
  /** The checked-out branch, null when detached. */
  const branch = useBranchesVM().branchInfo?.head ?? useRewriteVM().op?.branch ?? null;
  const splitting = !!useRewriteVM().op?.split;
  const dialogs = useDialogsStore();
  const close = () => dialogs.close(request);

  const units = ref<Block[]>(plan.units);
  const lanes = ref<LaneState[]>([]);
  let nextLane = 0;
  const { busy, error, run } = dialogTask();
  const expanded = ref<Set<number>>(new Set());
  const selected = ref<Map<number, Set<string>>>(new Map());
  let anchor: { card: number; line: string } | null = null;
  /** Where the plan put each block, so its reason is shown only there. */
  const proposedIn = new Map<string, number>();
  let nextId = 1;
  let nextKey = 1;
  /** The board is scrolled sideways, so the left-out column casts a shadow. */
  const scrolled = ref(false);

  const byId = computed(() => new Map(units.value.map((u, i) => [u.id, { ...u, index: i }])));
  const unitOf = (c: Card) => byId.value.get(c.unit)!;

  function fullCard(u: Block): Card {
    return { key: nextKey++, unit: u.id, lines: u.whole ? [] : u.lines.map((l) => l.id) };
  }

  const groups = ref<Group[]>([]);
  const outCards = ref<Card[]>([]);
  /** The changes each suggested message was written for, by commit. */
  const suggestedFor = new Map<number, string>();

  /** Lays the plan out. */
  function layOut() {
    lanes.value = plan.lanes.map((l, i) => ({ ...l, id: i, branch: i === HERE ? (branch ?? l.branch) : l.branch }));
    nextLane = lanes.value.length;
    nextId = 1;
    const used = new Set<string>();
    groups.value = plan.commits.map((c) => {
      const id = nextId++;
      for (const u of c.units) {
        used.add(u);
        proposedIn.set(u, id);
      }
      return {
        id,
        summary: c.summary,
        description: c.description,
        cards: c.units.map((u) => fullCard(plan.units.find((x) => x.id === u)!)),
        auto: true,
        lane: c.lane,
      };
    });
    outCards.value = plan.units.filter((u) => !used.has(u.id)).map(fullCard);
    for (const c of outCards.value) proposedIn.set(c.unit, OUT);
    noteSuggested();
  }

  // Typed messages and branch names are kept with the board they were typed on. For the same
  // changes all of it comes back; after new edits, the texts go to the commits they fit best.
  const kept = typedText<KeptBoard>("review", repoPath, branch, useRewriteVM().op?.split?.hash ?? null);
  kept.follow(() =>
    groups.value.some((g) => !g.auto) || lanes.value.some((l) => l.typed) ? keepBoard(plan, lanes.value, groups.value, outCards.value) : null,
  );
  layOut();
  if (kept.saved) {
    const same = sameBoard(kept.saved, plan);
    if (same) {
      lanes.value = same.lanes;
      groups.value = same.groups;
      outCards.value = same.out;
      nextLane = Math.max(...same.lanes.map((l) => l.id)) + 1;
      nextId = Math.max(0, ...same.groups.map((g) => g.id)) + 1;
      nextKey = Math.max(0, ...[...same.out, ...same.groups.flatMap((g) => g.cards)].map((c) => c.key)) + 1;
      noteSuggested();
    } else kept.restored.value = carryOver(kept.saved, plan, lanes.value, groups.value);
  }

  function startOver() {
    kept.restored.value = false;
    selected.value = new Map();
    expanded.value = new Set();
    layOut();
  }
  const headTime = plan.headTime;

  const laneById = computed(() => new Map(lanes.value.map((l) => [l.id, l])));
  /** Lanes shown: the checked-out branch, then every lane with a commit. */
  const shownLanes = computed(() => lanes.value.filter((l) => l.id === HERE || groups.value.some((g) => g.lane === l.id)));
  /** Commits in the order they are written: lane by lane, left to right. */
  const ordered = computed(() => shownLanes.value.flatMap((l) => groups.value.filter((g) => g.lane === l.id)));
  const groupsOf = (lane: number) => groups.value.filter((g) => g.lane === lane);
  const numberOf = (g: Group) => ordered.value.indexOf(g) + 1;
  const branchOf = (g: Group) => laneById.value.get(g.lane)?.branch ?? "";

  function cardsOf(col: number): Card[] {
    return col === OUT ? outCards.value : (groups.value.find((g) => g.id === col)?.cards ?? []);
  }

  function sorted(cards: Card[]): Card[] {
    return [...cards].sort((a, b) => (byId.value.get(a.unit)?.index ?? 0) - (byId.value.get(b.unit)?.index ?? 0));
  }

  function locate(key: number): { col: number; card: Card } | null {
    for (const col of [OUT, ...groups.value.map((g) => g.id)]) {
      const card = cardsOf(col).find((c) => c.key === key);
      if (card) return { col, card };
    }
    return null;
  }

  function setCards(col: number, cards: Card[]) {
    if (col === OUT) outCards.value = cards;
    else {
      const g = groups.value.find((x) => x.id === col);
      if (g) g.cards = cards;
    }
  }

  function newGroup(lane: number): number {
    const id = nextId++;
    groups.value.push({ id, summary: "", description: "", cards: [], auto: true, lane });
    return id;
  }

  /** Move a whole card, or some of its lines, to another commit. Lines of the same block in the
   * target commit join that block's card there. A new commit goes on the source's branch. */
  function move(key: number, target: Target, lines?: string[]) {
    const from = locate(key);
    if (!from) return;
    const u = unitOf(from.card);
    const col = target === "new" ? newGroup(groups.value.find((g) => g.id === from.col)?.lane ?? HERE) : target;
    if (col === from.col) return;
    const moving = u.whole || !lines ? from.card.lines : lines.filter((l) => from.card.lines.includes(l));
    if (!u.whole && !moving.length) return;
    const rest = u.whole || !lines ? [] : from.card.lines.filter((l) => !moving.includes(l));
    setCards(
      from.col,
      rest.length
        ? cardsOf(from.col).map((c) => (c.key === key ? { ...c, lines: rest } : c))
        : cardsOf(from.col).filter((c) => c.key !== key),
    );
    const there = cardsOf(col).find((c) => c.unit === u.id);
    const order = new Map(u.lines.map((l, i) => [l.id, i]));
    if (there && !u.whole) {
      const merged = [...new Set([...there.lines, ...moving])].sort((a, b) => (order.get(a) ?? 0) - (order.get(b) ?? 0));
      setCards(
        col,
        cardsOf(col).map((c) => (c.key === there.key ? { ...c, lines: merged } : c)),
      );
    } else if (!there) {
      setCards(col, [...cardsOf(col), { key: nextKey++, unit: u.id, lines: moving }]);
    }
    clearSelection(key);
  }

  function selectionOf(key: number): string[] {
    return [...(selected.value.get(key) ?? [])];
  }

  function clearSelection(key: number) {
    const m = new Map(selected.value);
    m.delete(key);
    selected.value = m;
    if (anchor?.card === key) anchor = null;
  }

  function clickLine(card: Card, line: BlockLine, e: MouseEvent) {
    if (unitOf(card).whole || busy.value) return;
    const m = new Map(selected.value);
    const set = new Set(m.get(card.key) ?? []);
    if (e.shiftKey && anchor?.card === card.key) {
      const a = card.lines.indexOf(anchor.line);
      const b = card.lines.indexOf(line.id);
      const [lo, hi] = a < b ? [a, b] : [b, a];
      for (const id of card.lines.slice(lo, hi + 1)) set.add(id);
    } else if (set.has(line.id)) set.delete(line.id);
    else set.add(line.id);
    anchor = { card: card.key, line: line.id };
    if (set.size) m.set(card.key, set);
    else m.delete(card.key);
    selected.value = m;
  }

  /** Move a card (or its selected lines) to what the Move to... select names. */
  function moveCard(card: Card, value: string) {
    const sel = selectionOf(card.key);
    move(card.key, value === "new" ? "new" : Number(value), sel.length ? sel : undefined);
  }

  function onDrop(e: Event, target: number) {
    const [key, part] = (e as CustomEvent<DropDetail>).detail.payload.id.split(":");
    const sel = part === "sel" ? selectionOf(Number(key)) : undefined;
    move(Number(key), target, sel);
  }

  function dragCard(e: PointerEvent, card: Card) {
    if (busy.value) return;
    const u = unitOf(card);
    startDrag(e, { tags: ["plan-unit"], id: String(card.key), label: `${u.symbol} · ${fileName(u.path)}` });
  }

  function dragLine(e: PointerEvent, card: Card, line: BlockLine) {
    const sel = selected.value.get(card.key);
    if (busy.value || !sel?.has(line.id)) return;
    e.stopPropagation();
    startDrag(e, {
      tags: ["plan-unit"],
      id: `${card.key}:sel`,
      label: t("dialogs.review.dragLines", { n: sel.size, symbol: unitOf(card).symbol }, sel.size),
    });
  }

  /** Swap a commit with its neighbour on the same branch. */
  function shift(g: Group, by: -1 | 1) {
    const same = groupsOf(g.lane);
    const other = same[same.indexOf(g) + by];
    if (!other) return;
    const list = [...groups.value];
    const a = list.indexOf(g);
    const b = list.indexOf(other);
    [list[a], list[b]] = [list[b], list[a]];
    groups.value = list;
  }

  function removeGroup(id: number) {
    groups.value = groups.value.filter((g) => g.id !== id);
  }

  const uniqueName = (name: string) => freeName(name, [...useBranchesVM().localBranches, ...lanes.value.map((l) => l.branch)]);

  /** Put a commit on another lane (last there), or on a new branch named after it. */
  async function setLane(g: Group, value: string) {
    let lane: number;
    if (value === "new") {
      const like = lanes.value.find((l) => l.kind === "new");
      const written = async () => (await useChangesVM().plan.message(repoPath, idsOf(g))).summary;
      const summary = g.summary.trim() || (await written().catch(() => "")) || "Update files";
      const name = await useBranchesVM().nameFor(repoPath, summary).catch(() => "feat/new-branch");
      lane = nextLane++;
      lanes.value.push({
        id: lane,
        branch: uniqueName(name),
        kind: "new",
        start: like?.start ?? branch,
        parent: like?.parent ?? null,
        reason: t("dialogs.review.ownBranch"),
      });
    } else lane = Number(value);
    if (lane === g.lane) return;
    groups.value = [...groups.value.filter((x) => x !== g), { ...g, lane }];
  }

  /** Fold a lane's commits into the checked-out branch, after its own. */
  function foldLane(id: number) {
    groups.value = [
      ...groups.value.filter((g) => g.lane !== id),
      ...groups.value.filter((g) => g.lane === id).map((g) => ({ ...g, lane: HERE })),
    ];
  }

  function allHere() {
    for (const l of shownLanes.value) if (l.id !== HERE) foldLane(l.id);
  }

  function toggleExpanded(key: number) {
    const s = new Set(expanded.value);
    if (s.has(key)) s.delete(key);
    else s.add(key);
    expanded.value = s;
  }

  function linesOf(card: Card): BlockLine[] {
    const u = unitOf(card);
    if (u.whole) return u.lines;
    const keep = new Set(card.lines);
    return u.lines.filter((l) => keep.has(l.id));
  }

  function shownLines(card: Card): BlockLine[] {
    const all = linesOf(card);
    return expanded.value.has(card.key) ? all : all.slice(0, COLLAPSED_LINES);
  }

  function counts(card: Card): { added: number; removed: number } {
    const u = unitOf(card);
    if (u.whole) return { added: u.added, removed: u.removed };
    const ls = linesOf(card);
    return { added: ls.filter((l) => l.kind === "+").length, removed: ls.filter((l) => l.kind === "-").length };
  }

  function isPartial(card: Card): boolean {
    const u = unitOf(card);
    return !u.whole && card.lines.length < u.lines.length;
  }

  /** The positions (in write order) of the commits holding some of each block. */
  const placesOf = computed(() => {
    const m = new Map<string, number[]>();
    ordered.value.forEach((g, i) =>
      g.cards.forEach((c) => {
        const list = m.get(c.unit) ?? [];
        if (!list.includes(i)) list.push(i);
        m.set(c.unit, list);
      }),
    );
    return m;
  });

  /** Why a card would not work in its commit: it uses a name that comes later, on another
   * branch, or not at all. A name defined by several blocks is fine once any of them is
   * committed at or before it on the same branch. */
  function warning(card: Card, col: number): string | null {
    if (col === OUT) return null;
    const g = groups.value.find((x) => x.id === col);
    if (!g) return null;
    const at = ordered.value.indexOf(g);
    const here = branchOf(g);
    for (const use of unitOf(card).uses) {
      const others = use.by.filter((d) => d !== card.unit);
      if (!others.length) continue;
      const places = others.flatMap((d) => placesOf.value.get(d) ?? []);
      if (places.some((p) => p <= at && branchOf(ordered.value[p]) === here)) continue;
      const elsewhere = places.find((p) => branchOf(ordered.value[p]) !== here);
      if (elsewhere !== undefined && !places.some((p) => branchOf(ordered.value[p]) === here))
        return t("dialogs.review.usesOther", { name: use.name, branch: branchOf(ordered.value[elsewhere]), here });
      return places.length ? t("dialogs.review.usesLater", { name: use.name }) : t("dialogs.review.usesUncommitted", { name: use.name });
    }
    return null;
  }

  const warnings = computed(() => groups.value.reduce((n, g) => n + g.cards.filter((c) => warning(c, g.id)).length, 0));

  /** For each commit (in write order), the later commits on its branch it needs first. */
  const needs = computed(() =>
    ordered.value.map((g, at) => {
      const here = branchOf(g);
      const out = new Set<number>();
      for (const c of g.cards)
        for (const use of unitOf(c).uses) {
          const places = use.by
            .filter((d) => d !== c.unit)
            .flatMap((d) => placesOf.value.get(d) ?? [])
            .filter((p) => branchOf(ordered.value[p]) === here);
          if (places.length && !places.some((p) => p <= at)) out.add(Math.min(...places));
        }
      return out;
    }),
  );
  const misordered = computed(() => needs.value.some((n) => n.size > 0));

  /** Move commits so each comes after the commits it needs, keeping the order otherwise. */
  function reorder() {
    const list = ordered.value;
    const n = list.length;
    const done = new Array<boolean>(n).fill(false);
    const order: number[] = [];
    while (order.length < n) {
      let next = -1;
      for (let i = 0; i < n && next < 0; i++) if (!done[i] && [...needs.value[i]].every((d) => done[d])) next = i;
      if (next < 0) next = done.indexOf(false); // a cycle: keep the earliest
      done[next] = true;
      order.push(next);
    }
    groups.value = order.map((i) => list[i]);
  }

  /** The plan's reason, while the block is still whole and where it was proposed. */
  function reasonFor(card: Card, col: number): string {
    const u = unitOf(card);
    return proposedIn.get(u.id) === col && !isPartial(card) ? u.reason : "";
  }

  /** What a commit takes: whole blocks by id, parts of blocks by line id. */
  function idsOf(g: Group): string[] {
    return sorted(g.cards).flatMap((c) => (unitOf(c).whole || !isPartial(c) ? [c.unit] : c.lines));
  }

  // Messages that were not edited follow the changes in their commit. The plan comes with them.
  function noteSuggested() {
    suggestedFor.clear();
    for (const g of groups.value) suggestedFor.set(g.id, JSON.stringify(idsOf(g)));
  }
  let timer: ReturnType<typeof setTimeout> | undefined;
  watch(
    () => JSON.stringify(groups.value.map((g) => [g.id, idsOf(g), g.auto])),
    () => {
      clearTimeout(timer);
      timer = setTimeout(refreshMessages, 250);
    },
  );

  async function refreshMessages() {
    for (const g of groups.value) {
      const ids = idsOf(g);
      const key = JSON.stringify(ids);
      if (!g.auto || suggestedFor.get(g.id) === key) continue;
      suggestedFor.set(g.id, key);
      if (!ids.length) {
        g.summary = "";
        g.description = "";
        continue;
      }
      try {
        const s = await useChangesVM().plan.message(repoPath, ids);
        if (!g.auto || suggestedFor.get(g.id) !== key) continue;
        g.summary = s.summary;
        g.description = s.description;
      } catch (e) {
        error.value = errorText(e);
      }
    }
  }

  function edited(g: Group) {
    g.auto = false;
  }

  function resetMessage(g: Group) {
    g.auto = true;
    suggestedFor.delete(g.id);
    void refreshMessages();
  }

  const filled = computed(() => ordered.value.filter((g) => g.cards.length));
  /** Lanes other than the checked-out branch that get commits. */
  const otherLanes = computed(() => shownLanes.value.filter((l) => l.id !== HERE && filled.value.some((g) => g.lane === l.id)));
  const newLanes = computed(() => otherLanes.value.filter((l) => l.kind === "new"));
  // The new branches' names are checked shortly after every change, as in New branch.
  const nameProblems = ref(new Map<number, string>());
  const checkingNames = ref(false);
  let nameTimer: ReturnType<typeof setTimeout> | undefined;
  const nameToken = newest();
  watch(
    () => JSON.stringify(newLanes.value.map((l) => [l.id, l.branch.trim()])),
    () => {
      clearTimeout(nameTimer);
      const list = newLanes.value.map((l) => ({ id: l.id, name: l.branch.trim() }));
      const mine = nameToken.begin();
      checkingNames.value = list.length > 0;
      if (!list.length) {
        nameProblems.value = new Map();
        return;
      }
      nameTimer = setTimeout(async () => {
        // A check that fails finds nothing: Confirm checks the names again.
        const found = await useBranchesVM()
          .nameProblems(repoPath, list.map((l) => l.name))
          .catch(() => []);
        if (!mine()) return;
        nameProblems.value = new Map(list.flatMap((l, i) => (found[i] ? [[l.id, found[i]] as const] : [])));
        checkingNames.value = false;
      }, 150);
    },
    { immediate: true },
  );
  const nameProblem = (lane: LaneState) => nameProblems.value.get(lane.id) ?? null;
  /** Merge the new branches back into the checked-out one, so the files keep every change. */
  const mergeBack = ref(false);
  const stays = computed(() => filled.value.some((g) => g.lane === HERE) || outCards.value.length > 0);

  const leaveNote = computed(() => {
    if (!otherLanes.value.length) return "";
    const names = otherLanes.value.map((l) => l.branch).join(", ");
    const merged = mergeBack.value ? otherLanes.value.filter((l) => l.kind !== "new") : otherLanes.value;
    if (!merged.length) return t("dialogs.review.filesStay");
    if (!stays.value && otherLanes.value.length === 1 && !mergeBack.value) return t("dialogs.review.checkedOutAfter", { names });
    return t("dialogs.review.leave", { names: merged.map((l) => l.branch).join(", ") }, merged.length);
  });

  function laneLine(l: LaneState): string {
    if (l.kind === "current") return splitting ? t("dialogs.review.laneSplit") : t("dialogs.review.laneCheckedOut");
    if (l.kind === "existing") return t("dialogs.review.laneExisting");
    const start = l.start ?? branch ?? "";
    return l.parent ? t("dialogs.review.laneNewUnder", { start, parent: l.parent }) : t("dialogs.review.laneNew", { start });
  }

  // Staggered dates: the commits get dates spread over a window instead of all being made now.
  const stagger = ref(false);
  const win = ref(defaultWindow());
  if (headTime) win.value.fromDate = toDateInput(headTime);
  const staggerPlan = computed<number[] | string>(() =>
    stagger.value
      ? spread(
          filled.value.map((g) => `plan-${g.id}`),
          segments(win.value, (headTime ?? 0) + 60),
        )
      : [],
  );
  const staggerError = computed(() => (typeof staggerPlan.value === "string" ? staggerPlan.value : null));

  function timeOf(g: Group): number | null {
    const p = staggerPlan.value;
    if (typeof p === "string") return null;
    return p[filled.value.indexOf(g)] ?? null;
  }

  const staggerSummary = computed(() => {
    const p = staggerPlan.value;
    if (typeof p === "string" || !p.length) return "";
    return p.length === 1
      ? t("dialogs.review.staggerOne", { when: formatWhen(p[0]) })
      : t("dialogs.review.staggerMany", { n: p.length, from: formatWhen(p[0]), to: formatWhen(p[p.length - 1]) });
  });

  const confirmLabel = computed(() => {
    const n = filled.value.length;
    const commits = t("dialogs.review.commits", n);
    const k = otherLanes.value.length + (filled.value.some((g) => g.lane === HERE) ? 1 : 0);
    if (k > 1) return t("dialogs.review.confirmOnMany", { commits, k });
    if (otherLanes.value.length) return t("dialogs.review.confirmOn", { commits, branch: otherLanes.value[0].branch });
    return t("dialogs.review.confirm", { commits });
  });

  /** Why Confirm cannot be pressed, or what it does. */
  const confirmTitle = computed(() => {
    if (warnings.value) return t("dialogs.review.fixWarnings");
    return t("dialogs.review.writeAll");
  });
  /** Confirm anyway can write it despite warnings. */
  const canWrite = computed(() => !busy.value && filled.value.length > 0 && !checkingNames.value);
  /** The dates, and each lane's name by its number. */
  const form = formCheck((): Record<string, string | null> => ({
    stagger: staggerError.value,
    ...Object.fromEntries(nameProblems.value),
  }));

  /** The board as the executor takes it: only lanes that get commits, the checked-out branch first. */
  function reviewed(): ReviewedPlan {
    const sent = [laneById.value.get(HERE)!, ...otherLanes.value];
    const index = new Map(sent.map((l, i) => [l.id, i]));
    const commits = filled.value.map((g): PlannedCommit => {
      const time = timeOf(g);
      return {
        message: messageText(g),
        units: idsOf(g),
        lane: index.get(g.lane) ?? 0,
        ...(time ? { time, offset: offsetAt(time) } : {}),
      };
    });
    return {
      commits,
      lanes: sent.map((l): LaneChoice => ({ branch: l.branch.trim(), kind: l.kind, start: l.start, parent: l.parent })),
      mergeBack: mergeBack.value && newLanes.value.length > 0,
    };
  }

  /** Asks when, and queues the board instead of writing it now. */
  function later() {
    if (!form.passes()) return;
    const queued = () => {
      kept.used();
      close();
    };
    dialogs.open("schedule", { mode: "commit", branch: branch ?? "", plan: reviewed(), queued });
  }

  async function confirm() {
    if (!form.passes()) return;
    await run(async () => {
      const message = await useChangesVM().plan.apply(repoPath, reviewed());
      kept.used();
      close();
      await useRewriteVM().committed(message);
    });
  }

  return reactive({
    plan,
    branch,
    splitting,
    busy,
    error,
    expanded,
    selected,
    scrolled,
    outCards,
    shownLanes,
    ordered,
    groupsOf,
    numberOf,
    unitOf,
    sorted,
    newGroup,
    clearSelection,
    clickLine,
    moveCard,
    onDrop,
    dragCard,
    dragLine,
    shift,
    removeGroup,
    setLane,
    foldLane,
    allHere,
    toggleExpanded,
    linesOf,
    shownLines,
    counts,
    isPartial,
    warning,
    warnings,
    misordered,
    reorder,
    reasonFor,
    edited,
    resetMessage,
    otherLanes,
    newLanes,
    nameProblem,
    mergeBack,
    leaveNote,
    laneLine,
    stagger,
    win,
    staggerError,
    staggerSummary,
    timeOf,
    confirmLabel,
    confirmTitle,
    canWrite,
    confirm,
    later,
    restored: kept.restored,
    startOver,
    close,
  });
}

const context = dialogContext<ReturnType<typeof create>>("review");
export const provideReview = (request: DialogRequest<"review">) => context.provide(create(request));
export const useReview = context.use;
