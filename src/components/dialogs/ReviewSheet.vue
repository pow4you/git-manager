<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ChevronLeftIcon, ChevronRightIcon, GitBranchIcon } from "lucide-vue-next";
import type { Block, BlockKind, BlockLine, CommitPlan, LaneChoice, PlannedCommit } from "@/api";
import { api, errorText } from "@/api";
import { useEscapeLayer } from "@/layers";
import { startDrag, type DropDetail } from "@/drag";
import { defaultWindow, segments, spread } from "@/spread";
import { formatWhen, offsetAt, toDateInput } from "@/when";
import SpreadFields from "@/components/ui/SpreadFields.vue";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";

// What one click on Commit would do, laid out to check before anything is written: one lane per
// branch, its commits from left to right, and the blocks of each commit. Confirm writes it all
// as one undoable step. `splitting`: a commit of a reshape is being redone in parts; every
// commit stays on the branch then, and the reshape's Abort covers it.
const { request } = defineProps<{ request: DialogRequest<"review"> }>();
const repoStore = useRepoStore();
const props = {
  repo: useReposStore().current?.path ?? "",
  plan: request.plan as CommitPlan,
  /** The checked-out branch, null when detached. */
  branch: repoStore.branchInfo?.head ?? repoStore.op?.branch ?? null,
  splitting: !!repoStore.op?.split,
};
const { plan, branch, splitting } = props;
const dialogs = useDialogsStore();
const close = () => dialogs.close(request);

/** Some or all lines of one block, in one commit. Whole blocks have no line ids. */
interface Card {
  key: number;
  unit: string;
  lines: string[];
}

interface Group {
  id: number;
  summary: string;
  description: string;
  cards: Card[];
  /** The message is still the suggested one, so it follows the commit's changes. */
  auto: boolean;
  /** Lane id. */
  lane: number;
}

interface LaneState {
  id: number;
  branch: string;
  kind: "current" | "existing" | "new";
  start: string | null;
  parent: string | null;
  reason: string;
}

/** The column of uncommitted changes. */
const OUT = -1;
/** The checked-out branch's lane. */
const HERE = 0;
type Target = number | "new";

const units = ref<Block[]>(props.plan.units);
const lanes = ref<LaneState[]>(
  props.plan.lanes.map((l, i) => ({ ...l, id: i, branch: i === HERE ? (props.branch ?? l.branch) : l.branch })),
);
let nextLane = lanes.value.length;
const busy = ref(false);
const error = ref<string | null>(null);
const expanded = ref<Set<number>>(new Set());
const selected = ref<Map<number, Set<string>>>(new Map());
let anchor: { card: number; line: string } | null = null;
/** Where the plan put each block, so its reason is shown only there. */
const proposedIn = new Map<string, number>();
useEscapeLayer(() => !busy.value && close());
let nextId = 1;
let nextKey = 1;
const COLLAPSED_LINES = 12;
const scrolled = ref(false);

const byId = computed(() => new Map(units.value.map((u, i) => [u.id, { ...u, index: i }])));
const unitOf = (c: Card) => byId.value.get(c.unit)!;

function fullCard(u: Block): Card {
  return { key: nextKey++, unit: u.id, lines: u.whole ? [] : u.lines.map((l) => l.id) };
}

const used = new Set<string>();
const groups = ref<Group[]>(
  props.plan.commits.map((c) => {
    const id = nextId++;
    for (const u of c.units) {
      used.add(u);
      proposedIn.set(u, id);
    }
    return {
      id,
      summary: c.summary,
      description: c.description,
      cards: c.units.map((u) => fullCard(props.plan.units.find((x) => x.id === u)!)),
      auto: true,
      lane: c.lane,
    };
  }),
);
const outCards = ref<Card[]>(props.plan.units.filter((u) => !used.has(u.id)).map(fullCard));
for (const c of outCards.value) proposedIn.set(c.unit, OUT);
const headTime = props.plan.headTime;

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
    setCards(col, cardsOf(col).map((c) => (c.key === there.key ? { ...c, lines: merged } : c)));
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

function onMove(card: Card, e: Event) {
  const el = e.target as HTMLSelectElement;
  const v = el.value;
  el.value = "";
  const sel = selectionOf(card.key);
  move(card.key, v === "new" ? "new" : Number(v), sel.length ? sel : undefined);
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
    label: `${sel.size} ${sel.size === 1 ? "line" : "lines"} of ${unitOf(card).symbol}`,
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

/** Put a commit on another lane (last there), or on a new branch named after it. */
async function setLane(g: Group, e: Event) {
  const el = e.target as HTMLSelectElement;
  const v = el.value;
  el.value = String(g.lane);
  let lane: number;
  if (v === "new") {
    const like = lanes.value.find((l) => l.kind === "new");
    const name = await api.branchNameFor(props.repo, g.summary.trim() || "Update files").catch(() => "feat/new-branch");
    lane = nextLane++;
    lanes.value.push({
      id: lane,
      branch: uniqueName(name),
      kind: "new",
      start: like?.start ?? props.branch,
      parent: like?.parent ?? null,
      reason: "Put on a branch of its own here.",
    });
  } else lane = Number(v);
  if (lane === g.lane) return;
  groups.value = [...groups.value.filter((x) => x !== g), { ...g, lane }];
}

function uniqueName(name: string): string {
  const taken = new Set(lanes.value.map((l) => l.branch));
  if (!taken.has(name)) return name;
  let i = 2;
  while (taken.has(`${name}-${i}`)) i++;
  return `${name}-${i}`;
}

/** Fold a lane's commits into the checked-out branch, after its own. */
function foldLane(id: number) {
  groups.value = [...groups.value.filter((g) => g.lane !== id), ...groups.value.filter((g) => g.lane === id).map((g) => ({ ...g, lane: HERE }))];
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

function fileName(path: string) {
  return path.split("/").pop() ?? path;
}

function folder(path: string) {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i + 1);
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

const KIND_LABEL: Partial<Record<BlockKind, string>> = {
  dependency: "dependency",
  config: "config",
  test: "test",
  format: "formatting",
  comment: "comment",
  docs: "docs",
};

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
      return `Uses ${use.name}, which goes to ${branchOf(ordered.value[elsewhere])}, not ${here}.`;
    return places.length ? `Uses ${use.name}, which is added in a later commit.` : `Uses ${use.name}, which is left uncommitted.`;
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
const suggestedFor = new Map<number, string>(groups.value.map((g) => [g.id, JSON.stringify(idsOf(g))]));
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
      const s = await api.commitPlanMessage(props.repo, ids);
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
const missingMessage = computed(() => filled.value.some((g) => !g.summary.trim()));
/** Lanes other than the checked-out branch that get commits. */
const otherLanes = computed(() => shownLanes.value.filter((l) => l.id !== HERE && filled.value.some((g) => g.lane === l.id)));
const newLanes = computed(() => otherLanes.value.filter((l) => l.kind === "new"));
const badName = computed(() => newLanes.value.find((l) => !l.branch.trim() || l.branch.trim() === props.branch));
/** Merge the new branches back into the checked-out one, so the files keep every change. */
const mergeBack = ref(false);
const stays = computed(() => filled.value.some((g) => g.lane === HERE) || outCards.value.length > 0);

const leaveNote = computed(() => {
  if (!otherLanes.value.length) return "";
  const names = otherLanes.value.map((l) => l.branch).join(", ");
  const merged = mergeBack.value ? otherLanes.value.filter((l) => l.kind !== "new") : otherLanes.value;
  if (!merged.length) return "Your files stay as they are.";
  if (!stays.value && otherLanes.value.length === 1 && !mergeBack.value) return `${names} is checked out afterwards, with the changes.`;
  return `The changes on ${merged.map((l) => l.branch).join(", ")} leave your files and stay on ${merged.length === 1 ? "that branch" : "those branches"}.`;
});

function laneLine(l: LaneState): string {
  if (l.kind === "current") return props.splitting ? "the commit being split" : "checked out";
  if (l.kind === "existing") return "existing branch";
  return `new, from ${l.start ?? props.branch}${l.parent ? `, under ${l.parent}` : ""}`;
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
  const plan = staggerPlan.value;
  if (typeof plan === "string") return null;
  return plan[filled.value.indexOf(g)] ?? null;
}

const staggerSummary = computed(() => {
  const plan = staggerPlan.value;
  if (typeof plan === "string" || !plan.length) return "";
  return plan.length === 1
    ? `The commit is dated ${formatWhen(plan[0])}.`
    : `${plan.length} commits between ${formatWhen(plan[0])} and ${formatWhen(plan[plan.length - 1])}, after the current commit.`;
});

const confirmLabel = computed(() => {
  const n = filled.value.length;
  const commits = `${n} ${n === 1 ? "commit" : "commits"}`;
  const k = otherLanes.value.length + (filled.value.some((g) => g.lane === HERE) ? 1 : 0);
  return k > 1 ? `Confirm (${commits} on ${k} branches)` : otherLanes.value.length ? `Confirm (${commits} on ${otherLanes.value[0].branch})` : `Confirm (${commits})`;
});

async function confirm() {
  busy.value = true;
  error.value = null;
  try {
    // Only the lanes that get commits go to the executor, the checked-out branch first.
    const sent = [laneById.value.get(HERE)!, ...otherLanes.value];
    const index = new Map(sent.map((l, i) => [l.id, i]));
    const laneChoices: LaneChoice[] = sent.map((l) => ({ branch: l.branch.trim(), kind: l.kind, start: l.start, parent: l.parent }));
    const commits = filled.value.map((g): PlannedCommit => {
      const time = timeOf(g);
      return {
        message: g.description.trim() ? `${g.summary.trim()}\n\n${g.description.trim()}` : g.summary.trim(),
        units: idsOf(g),
        lane: index.get(g.lane) ?? 0,
        ...(time ? { time, offset: offsetAt(time) } : {}),
      };
    });
    const message = await api.commitPlanApply(props.repo, commits, laneChoices, mergeBack.value);
    close();
    await useOperationsStore().committed(message);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" aria-label="Review the commits">
      <header>
        <h2>Review the commits</h2>
        <p class="muted">
          {{ plan.staged ? "What is staged" : "Every uncommitted change" }}, cut into blocks and grouped where something ties
          them together. Each lane is a branch; its commits are written from left to right. Drag a block by its header,
          or click lines (Shift for a range) to move only those. Blocks without a link start under Left uncommitted,
          with the reason. Confirm writes everything at once{{ splitting ? "" : "; Undo takes it all back" }}.
        </p>
      </header>

      <div class="board" @scroll="scrolled = ($event.target as HTMLElement).scrollLeft > 0">
        <section
          class="column out"
          :class="{ pinned: scrolled }"
          data-accept="plan-unit"
          data-hint-plan-unit="Leave uncommitted"
          @gm-drop="onDrop($event, OUT)"
        >
          <h3>Left uncommitted</h3>
          <p v-if="!outCards.length" class="muted hint">Drop changes here to keep them out of every commit.</p>
          <article v-for="card in sorted(outCards)" :key="card.key" class="card">
            <div class="card-head" @pointerdown="dragCard($event, card)">
              <span class="symbol">{{ unitOf(card).symbol }}</span>
              <span v-if="KIND_LABEL[unitOf(card).kind]" class="kind">{{ KIND_LABEL[unitOf(card).kind] }}</span>
              <span v-if="isPartial(card)" class="kind" title="Other lines of this block are in a commit">part</span>
              <span class="spacer" />
              <span class="count"
                ><span class="add">+{{ counts(card).added }}</span> <span class="del">-{{ counts(card).removed }}</span></span
              >
            </div>
            <div class="file" :title="unitOf(card).path">
              <span class="muted">{{ folder(unitOf(card).path) }}</span>{{ fileName(unitOf(card).path)
              }}<span v-if="unitOf(card).label !== unitOf(card).symbol" class="muted"> · {{ unitOf(card).label }}</span>
            </div>
            <div v-if="reasonFor(card, OUT)" class="reason">{{ reasonFor(card, OUT) }}</div>
            <div v-if="linesOf(card).length" class="lines" :class="{ fixed: unitOf(card).whole }">
              <div
                v-for="(l, k) in shownLines(card)"
                :key="l.id || k"
                class="line"
                :class="[l.kind === '+' ? 'l-add' : 'l-del', { sel: selected.get(card.key)?.has(l.id) }]"
                @click="clickLine(card, l, $event)"
                @pointerdown="dragLine($event, card, l)"
              >
                <span class="no">{{ l.oldNo ?? "" }}</span><span class="no">{{ l.newNo ?? "" }}</span
                ><span class="text">{{ l.kind }}{{ l.text }}</span>
              </div>
            </div>
            <div class="card-tools">
              <select class="move" :value="''" :disabled="busy" @change="onMove(card, $event)">
                <option value="" disabled>
                  {{ selected.get(card.key)?.size ? `Move ${selected.get(card.key)?.size} lines to...` : "Move to..." }}
                </option>
                <option v-for="o in ordered" :key="o.id" :value="o.id">{{ numberOf(o) }}. {{ o.summary || "(no message)" }}</option>
                <option value="new">New commit</option>
              </select>
              <button v-if="selected.get(card.key)?.size" class="mini" @click="clearSelection(card.key)">Clear selection</button>
              <span class="spacer" />
              <button v-if="linesOf(card).length > COLLAPSED_LINES" class="mini" @click="toggleExpanded(card.key)">
                {{ expanded.has(card.key) ? "Fewer lines" : `All ${linesOf(card).length} lines` }}
              </button>
            </div>
          </article>
        </section>

        <div v-for="lane in shownLanes" :key="lane.id" class="lane" :class="lane.kind">
          <div class="lane-head">
            <div class="lane-name">
              <GitBranchIcon :size="13" />
              <input
                v-if="lane.kind === 'new'"
                v-model="lane.branch"
                spellcheck="false"
                :disabled="busy"
                aria-label="Name of the new branch"
              />
              <span v-else class="mono">{{ lane.branch || "(detached)" }}</span>
              <span class="lane-kind">{{ laneLine(lane) }}</span>
              <span class="spacer" />
              <button
                v-if="lane.id !== HERE"
                class="mini"
                :disabled="busy"
                :title="`Commit these on ${branch} instead, after its other commits`"
                @click="foldLane(lane.id)"
              >
                Move to {{ branch }}
              </button>
            </div>
            <p v-if="lane.reason" class="lane-reason">{{ lane.reason }}</p>
          </div>
          <div class="lane-cols">
            <section
              v-for="g in groupsOf(lane.id)"
              :key="g.id"
              class="column"
              data-accept="plan-unit"
              :data-hint-plan-unit="`Move to commit ${numberOf(g)}`"
              @gm-drop="onDrop($event, g.id)"
            >
              <div class="col-head">
                <span class="num">{{ numberOf(g) }}</span>
                <button class="icon" :disabled="groupsOf(lane.id)[0] === g || busy" title="Commit earlier" @click="shift(g, -1)">
                  <ChevronLeftIcon :size="14" />
                </button>
                <button
                  class="icon"
                  :disabled="groupsOf(lane.id)[groupsOf(lane.id).length - 1] === g || busy"
                  title="Commit later"
                  @click="shift(g, 1)"
                >
                  <ChevronRightIcon :size="14" />
                </button>
                <span v-if="timeOf(g)" class="when" title="Author and commit date">{{ formatWhen(timeOf(g)!) }}</span>
                <span class="spacer" />
                <select
                  v-if="!splitting && branch"
                  class="move"
                  :value="String(g.lane)"
                  :disabled="busy"
                  title="The branch this commit goes on"
                  @change="setLane(g, $event)"
                >
                  <option v-for="l in shownLanes" :key="l.id" :value="String(l.id)">{{ l.branch }}</option>
                  <option value="new">New branch</option>
                </select>
                <button
                  v-if="!g.auto"
                  class="mini"
                  title="Replace the message with a suggestion for this commit's changes"
                  @click="resetMessage(g)"
                >
                  Suggest
                </button>
                <button v-if="!g.cards.length" class="mini" title="Remove this commit" @click="removeGroup(g.id)">Remove</button>
              </div>
              <input
                v-model="g.summary"
                class="summary"
                placeholder="Summary (required)"
                :disabled="busy"
                aria-label="Commit summary"
                @input="edited(g)"
              />
              <textarea
                v-model="g.description"
                rows="3"
                placeholder="Description"
                :disabled="busy"
                aria-label="Commit description"
                @input="edited(g)"
              />
              <p v-if="!g.cards.length" class="muted hint">Empty; it is skipped.</p>

              <article v-for="card in sorted(g.cards)" :key="card.key" class="card" :class="{ warn: warning(card, g.id) }">
                <div class="card-head" @pointerdown="dragCard($event, card)">
                  <span class="symbol">{{ unitOf(card).symbol }}</span>
                  <span v-if="KIND_LABEL[unitOf(card).kind]" class="kind">{{ KIND_LABEL[unitOf(card).kind] }}</span>
                  <span v-if="isPartial(card)" class="kind" title="Other lines of this block are elsewhere">part</span>
                  <span class="spacer" />
                  <span class="count"
                    ><span class="add">+{{ counts(card).added }}</span>
                    <span class="del">-{{ counts(card).removed }}</span></span
                  >
                </div>
                <div class="file" :title="unitOf(card).path">
                  <span class="muted">{{ folder(unitOf(card).path) }}</span>{{ fileName(unitOf(card).path)
                  }}<span v-if="unitOf(card).label !== unitOf(card).symbol" class="muted"> · {{ unitOf(card).label }}</span>
                </div>
                <div v-if="reasonFor(card, g.id)" class="reason">{{ reasonFor(card, g.id) }}</div>
                <div v-if="warning(card, g.id)" class="warn-text">{{ warning(card, g.id) }}</div>
                <div v-if="linesOf(card).length" class="lines" :class="{ fixed: unitOf(card).whole }">
                  <div
                    v-for="(l, k) in shownLines(card)"
                    :key="l.id || k"
                    class="line"
                    :class="[l.kind === '+' ? 'l-add' : 'l-del', { sel: selected.get(card.key)?.has(l.id) }]"
                    @click="clickLine(card, l, $event)"
                    @pointerdown="dragLine($event, card, l)"
                  >
                    <span class="no">{{ l.oldNo ?? "" }}</span><span class="no">{{ l.newNo ?? "" }}</span
                    ><span class="text">{{ l.kind }}{{ l.text }}</span>
                  </div>
                </div>
                <div class="card-tools">
                  <select class="move" :value="''" :disabled="busy" @change="onMove(card, $event)">
                    <option value="" disabled>
                      {{ selected.get(card.key)?.size ? `Move ${selected.get(card.key)?.size} lines to...` : "Move to..." }}
                    </option>
                    <option v-for="o in ordered.filter((x) => x.id !== g.id)" :key="o.id" :value="o.id">
                      {{ numberOf(o) }}. {{ o.summary || "(no message)" }}
                    </option>
                    <option value="new">New commit</option>
                    <option :value="OUT">Leave uncommitted</option>
                  </select>
                  <button v-if="selected.get(card.key)?.size" class="mini" @click="clearSelection(card.key)">
                    Clear selection
                  </button>
                  <span class="spacer" />
                  <button v-if="linesOf(card).length > COLLAPSED_LINES" class="mini" @click="toggleExpanded(card.key)">
                    {{ expanded.has(card.key) ? "Fewer lines" : `All ${linesOf(card).length} lines` }}
                  </button>
                  <span v-if="unitOf(card).moreLines && expanded.has(card.key)" class="muted small">
                    {{ unitOf(card).moreLines }} more not shown
                  </span>
                </div>
              </article>
            </section>
            <button class="add-col" :disabled="busy" @click="newGroup(lane.id)">Add commit</button>
          </div>
        </div>
      </div>

      <div v-if="otherLanes.length" class="options">
        <label v-if="newLanes.length" class="check">
          <input v-model="mergeBack" type="checkbox" :disabled="busy" />
          Merge {{ newLanes.length === 1 ? newLanes[0].branch : "the new branches" }} back into {{ branch }}
        </label>
        <span class="muted small">{{ leaveNote }}</span>
      </div>
      <div v-if="stagger" class="options">
        <SpreadFields v-model="win" :disabled="busy" />
        <span class="small" :class="staggerError ? 'bad' : 'muted'">{{ staggerError ?? staggerSummary }}</span>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <button v-if="otherLanes.length" :disabled="busy" :title="`Turn branching off for this commit`" @click="allHere">
          Everything on {{ branch }}
        </button>
        <label class="check" title="Spread the commit dates over a window instead of committing them all now">
          <input v-model="stagger" type="checkbox" :disabled="busy" />
          Stagger dates
        </label>
        <span class="spacer muted small">
          <template v-if="warnings">{{ warnings }} {{ warnings === 1 ? "block uses" : "blocks use" }} something its commit will not have. </template>
          {{ outCards.length ? `${outCards.length} left uncommitted. ` : "" }}{{
            splitting ? "Continue the reshape afterwards." : "Undo is available afterwards."
          }}
        </span>
        <button
          v-if="misordered"
          :disabled="busy"
          title="Move commits so every commit comes after the commits whose names it uses"
          @click="reorder"
        >
          Reorder commits
        </button>
        <button :disabled="busy" @click="close">Cancel</button>
        <button
          v-if="warnings"
          :disabled="busy || !filled.length || missingMessage || !!staggerError || !!badName"
          title="Write the commits even though some will not build on their own"
          @click="confirm"
        >
          Confirm anyway
        </button>
        <button
          class="primary"
          :disabled="busy || !filled.length || missingMessage || !!staggerError || !!badName || warnings > 0"
          :title="
            missingMessage
              ? 'Every commit needs a summary.'
              : badName
                ? 'Give every new branch a name of its own.'
                : warnings
                  ? 'Some blocks use something their commit will not have; move them, or Reorder commits.'
                  : 'Write every commit and branch at once'
          "
          @click="confirm"
        >
          {{ busy ? "Committing..." : confirmLabel }}
        </button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: var(--backdrop);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(87.5rem, 97vw);
  height: min(51.25rem, 94vh);
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 1rem 1.25rem 0.5rem;
}

h2 {
  margin: 0 0 0.25rem;
  font-size: 1rem;
}

header p {
  margin: 0;
}

.body {
  padding: 0.75rem 1.25rem;
}

.board {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 0.625rem;
  align-items: stretch;
  overflow-x: auto;
  padding: 0.5rem 1.25rem 0.75rem;
}

.column {
  flex: 0 0 22.5rem;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.5rem;
  overflow-y: auto;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

/* Pinned at the left so it stays in view however many commits there are. The first shadow
   covers the board's padding strip, where scrolled columns would show. */
.column.out {
  position: sticky;
  left: 1.25rem;
  z-index: 1;
  flex-basis: 21.25rem;
  border-style: dashed;
  box-shadow: -1.3125rem 0 0 var(--bg);
}

.column.out.pinned {
  box-shadow:
    -1.3125rem 0 0 var(--bg),
    0.5rem 0 0.75rem -0.375rem rgb(0 0 0 / 0.2);
}

h3 {
  margin: 0.125rem 0.125rem 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
}

.col-head {
  display: flex;
  align-items: center;
  gap: 0.125rem;
}

.num {
  min-width: 1.125rem;
  font-weight: 600;
  color: var(--text-muted);
}

.icon {
  display: inline-grid;
  place-items: center;
  padding: 0.125rem;
}

.spacer {
  flex: 1;
}

.summary,
textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.25rem 0.375rem;
  resize: vertical;
  user-select: text;
}

.summary {
  font-weight: 600;
}

textarea {
  font-size: 0.75rem;
}

select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.0625rem 0.25rem;
}

.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
}

.hint {
  margin: 0.125rem;
  font-size: 0.75rem;
}

.card {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 0.1875rem;
  padding: 0.375rem 0.5rem;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.card.warn {
  border-color: var(--warn);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  min-width: 0;
  cursor: grab;
}

.symbol {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--mono);
  font-weight: 600;
  font-size: 0.75rem;
}

.kind {
  flex: none;
  padding: 0 0.3125rem;
  font-size: 0.625rem;
  line-height: 0.9375rem;
  border-radius: 0.5rem;
  background: var(--bg-subtle);
  border: 0.0625rem solid var(--border);
  color: var(--text-muted);
}

.file {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.75rem;
}

.count {
  flex: none;
  font-size: 0.6875rem;
  font-family: var(--mono);
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}

.reason {
  font-size: 0.75rem;
  color: var(--text-muted);
}

.warn-text {
  font-size: 0.75rem;
  color: var(--warn);
}

.card-tools {
  display: flex;
  gap: 0.375rem;
  align-items: center;
}

.move {
  font-size: 0.6875rem;
  max-width: 12.5rem;
}

.lines {
  margin: 0.125rem 0 0;
  overflow-x: auto;
  font-family: var(--mono);
  font-size: 0.6875rem;
  line-height: 1.45;
  background: var(--bg-subtle);
  border-radius: var(--radius);
  padding: 0.125rem 0;
}

.line {
  display: flex;
  white-space: pre;
  cursor: pointer;
}

.lines.fixed .line {
  cursor: default;
}

.no {
  flex: none;
  width: 1.875rem;
  padding-right: 0.25rem;
  text-align: right;
  color: var(--text-muted);
  user-select: none;
}

.text {
  padding: 0 0.375rem 0 0.125rem;
}

.l-add {
  background: var(--diff-add);
}

.l-del {
  background: var(--diff-del);
}

.line.sel {
  outline: 0.0625rem solid var(--accent);
  outline-offset: -0.0625rem;
  background: color-mix(in srgb, var(--accent) 22%, transparent);
  cursor: grab;
}

.add-col {
  flex: 0 0 auto;
  align-self: flex-start;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

/* Settings for the whole plan: merging new branches back, the stagger window. */
.options {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.375rem 1rem;
  padding: 0.5rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

.check {
  display: inline-flex;
  align-items: center;
  gap: 0.3125rem;
}

.bad {
  color: var(--danger);
}

.when {
  margin-left: 0.25rem;
  font-size: 0.6875rem;
  color: var(--text-muted);
  white-space: nowrap;
}

/* One branch: its name, where it starts, why the commits go there, then its commits. */
.lane {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  min-height: 0;
  padding: 0.375rem;
  border: 0.0625rem solid var(--border);
  border-top: 0.1875rem solid var(--text-muted);
  border-radius: var(--radius);
}

.lane.new,
.lane.existing {
  border-top-color: var(--accent);
}

.lane-head {
  max-width: 45rem;
  padding: 0 0.125rem;
}

.lane-name {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  font-weight: 600;
}

.lane-name input {
  min-width: 14rem;
  font: inherit;
  font-family: var(--mono);
  font-size: 0.8125rem;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--accent);
  border-radius: var(--radius);
  padding: 0.0625rem 0.375rem;
}

.lane-kind {
  font-weight: 400;
  font-size: 0.75rem;
  color: var(--text-muted);
}

.lane-reason {
  margin: 0.125rem 0 0;
  font-size: 0.75rem;
  color: var(--text-muted);
}

.lane-cols {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 0.5rem;
  align-items: stretch;
}

.small {
  font-size: 0.75rem;
}
</style>
