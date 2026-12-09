<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-vue-next";
import type { SplitKind, SplitLine, SplitUnit } from "../api";
import { api, errorText } from "../api";
import { useEscapeLayer } from "../layers";
import { startDrag, type DropDetail } from "../drag";

// `splitting`: a commit of a reshape is being redone in parts; there is no Undo then, the
// reshape's Abort covers it.
const props = defineProps<{ repo: string; splitting: boolean }>();
const emit = defineEmits<{ close: []; done: [message: string] }>();

/** Some or all lines of one block, in one column. Whole blocks have no line ids. */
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
  /** The message is still the suggested one, so it follows the group's changes. */
  auto: boolean;
}

/** The column of uncommitted changes. */
const OUT = -1;
type Target = number | "new";

const units = ref<SplitUnit[]>([]);
const groups = ref<Group[]>([]);
const outCards = ref<Card[]>([]);
const loading = ref(true);
const busy = ref(false);
const error = ref<string | null>(null);
/** Blocks shown with all their lines. */
const expanded = ref<Set<number>>(new Set());
/** Selected line ids per card, and the last clicked line for shift-click ranges. */
const selected = ref<Map<number, Set<string>>>(new Map());
let anchor: { card: number; line: string } | null = null;
/** Where the proposal put each block, so its reason is shown only there. */
const proposedIn = new Map<string, number>();
useEscapeLayer(() => !busy.value && emit("close"));
let nextId = 1;
let nextKey = 1;
const COLLAPSED_LINES = 12;
/** The board is scrolled sideways: Left uncommitted stays pinned over the commits. */
const scrolled = ref(false);

const byId = computed(() => new Map(units.value.map((u, i) => [u.id, { ...u, index: i }])));
const unitOf = (c: Card) => byId.value.get(c.unit)!;

function fullCard(u: SplitUnit): Card {
  return { key: nextKey++, unit: u.id, lines: u.whole ? [] : u.lines.map((l) => l.id) };
}

onMounted(async () => {
  try {
    const p = await api.splitPropose(props.repo);
    units.value = p.units;
    const used = new Set<string>();
    groups.value = p.groups.map((g) => {
      const id = nextId++;
      for (const u of g.units) {
        used.add(u);
        proposedIn.set(u, id);
      }
      return {
        id,
        summary: g.summary,
        description: g.description,
        cards: g.units.map((u) => fullCard(p.units.find((x) => x.id === u)!)),
        auto: true,
      };
    });
    outCards.value = p.units.filter((u) => !used.has(u.id)).map(fullCard);
    for (const c of outCards.value) proposedIn.set(c.unit, OUT);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

function cardsOf(col: number): Card[] {
  return col === OUT ? outCards.value : (groups.value.find((g) => g.id === col)?.cards ?? []);
}

function sorted(cards: Card[]): Card[] {
  return [...cards].sort((a, b) => (byId.value.get(a.unit)?.index ?? 0) - (byId.value.get(b.unit)?.index ?? 0));
}

function colIndex(col: number): number {
  return groups.value.findIndex((g) => g.id === col);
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

/** Move a whole card, or some of its lines, to another column. Lines of the same block in the
 * target column join that block's card there. */
function move(key: number, target: Target, lines?: string[]) {
  const from = locate(key);
  if (!from) return;
  const u = unitOf(from.card);
  let col: number;
  if (target === "new") {
    col = nextId++;
    groups.value.push({ id: col, summary: "", description: "", cards: [], auto: true });
  } else col = target;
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

function clickLine(card: Card, line: SplitLine, e: MouseEvent) {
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
  startDrag(e, { tags: ["split-unit"], id: String(card.key), label: `${u.symbol} · ${fileName(u.path)}` });
}

function dragLine(e: PointerEvent, card: Card, line: SplitLine) {
  const sel = selected.value.get(card.key);
  if (busy.value || !sel?.has(line.id)) return;
  e.stopPropagation();
  startDrag(e, {
    tags: ["split-unit"],
    id: `${card.key}:sel`,
    label: `${sel.size} ${sel.size === 1 ? "line" : "lines"} of ${unitOf(card).symbol}`,
  });
}

function shift(i: number, by: number) {
  const list = [...groups.value];
  const [g] = list.splice(i, 1);
  list.splice(i + by, 0, g);
  groups.value = list;
}

function addGroup() {
  groups.value.push({ id: nextId++, summary: "", description: "", cards: [], auto: true });
}

function removeGroup(id: number) {
  groups.value = groups.value.filter((g) => g.id !== id);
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

function linesOf(card: Card): SplitLine[] {
  const u = unitOf(card);
  if (u.whole) return u.lines;
  const keep = new Set(card.lines);
  return u.lines.filter((l) => keep.has(l.id));
}

function shownLines(card: Card): SplitLine[] {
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

const KIND_LABEL: Partial<Record<SplitKind, string>> = {
  dependency: "dependency",
  config: "config",
  test: "test",
  format: "formatting",
  comment: "comment",
  docs: "docs",
};

/** Index of the earliest group holding lines of each block; blocks only left out are absent. */
const firstPlace = computed(() => {
  const m = new Map<string, number>();
  groups.value.forEach((g, i) => g.cards.forEach((c) => !m.has(c.unit) && m.set(c.unit, i)));
  return m;
});

/** Why a card would not work in its column: it uses a name that comes later or not at all.
 * A name defined by several blocks is fine once any of them is committed at or before it. */
function warning(card: Card, col: number): string | null {
  if (col === OUT) return null;
  const at = colIndex(col);
  for (const use of unitOf(card).uses) {
    const others = use.by.filter((d) => d !== card.unit);
    if (!others.length) continue;
    const places = others.map((d) => firstPlace.value.get(d)).filter((p): p is number => p !== undefined);
    if (places.some((p) => p <= at)) continue;
    return places.length
      ? `Uses ${use.name}, which is added in a later commit.`
      : `Uses ${use.name}, which is left uncommitted.`;
  }
  return null;
}

const warnings = computed(() => groups.value.reduce((n, g) => n + g.cards.filter((c) => warning(c, g.id)).length, 0));

/** The proposal's reason, while the block is still whole and where it was proposed. */
function reasonFor(card: Card, col: number): string {
  const u = unitOf(card);
  return proposedIn.get(u.id) === col && !isPartial(card) ? u.reason : "";
}

/** What a group commits: whole blocks by id, parts of blocks by line id. */
function idsOf(g: Group): string[] {
  return sorted(g.cards).flatMap((c) => (unitOf(c).whole || !isPartial(c) ? [c.unit] : c.lines));
}

// Messages that were not edited follow the changes in their group.
let timer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => JSON.stringify(groups.value.map((g) => [g.id, idsOf(g), g.auto])),
  () => {
    clearTimeout(timer);
    timer = setTimeout(refreshMessages, 250);
  },
);
const suggestedFor = new Map<number, string>();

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
      const s = await api.splitMessage(props.repo, ids);
      if (!g.auto || suggestedFor.get(g.id) !== key) continue;
      g.summary = s.summary;
      g.description = s.description;
    } catch (e) {
      error.value = errorText(e);
    }
  }
}
// The proposal comes with messages already.
watch(
  () => loading.value,
  (l) => {
    if (!l) for (const g of groups.value) suggestedFor.set(g.id, JSON.stringify(idsOf(g)));
  },
);

function edited(g: Group) {
  g.auto = false;
}

function resetMessage(g: Group) {
  g.auto = true;
  suggestedFor.delete(g.id);
  void refreshMessages();
}

const filled = computed(() => groups.value.filter((g) => g.cards.length));
const missingMessage = computed(() => filled.value.some((g) => !g.summary.trim()));

async function commitAll() {
  busy.value = true;
  error.value = null;
  try {
    const msg = await api.splitCommit(
      props.repo,
      filled.value.map((g) => ({
        message: g.description.trim() ? `${g.summary.trim()}\n\n${g.description.trim()}` : g.summary.trim(),
        units: idsOf(g),
      })),
    );
    emit("done", msg);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Split changes into commits">
      <header>
        <h2>Split changes into commits</h2>
        <p class="muted">
          Covers every uncommitted change, staged or not, cut into one block per function, rule or key. Blocks are
          grouped only where something ties them together; the rest starts under Left uncommitted with the reason.
          Each column becomes one commit, from left to right. Drag a block by its header; click lines (Shift for a
          range) to move only those. Your files are not touched.
        </p>
      </header>

      <div v-if="loading" class="body muted">Reading the changes...</div>
      <div
        v-else-if="units.length"
        class="board"
        @scroll="scrolled = ($event.target as HTMLElement).scrollLeft > 0"
      >
        <section
          v-for="col in [OUT, ...groups.map((g) => g.id)]"
          :key="col"
          class="column"
          :class="{ out: col === OUT, pinned: col === OUT && scrolled }"
          data-accept="split-unit"
          :data-hint-split-unit="col === OUT ? 'Leave uncommitted' : `Move to commit ${colIndex(col) + 1}`"
          @gm-drop="onDrop($event, col)"
        >
          <template v-if="col === OUT">
            <h3>Left uncommitted</h3>
            <p v-if="!outCards.length" class="muted hint">Drop changes here to keep them out of every commit.</p>
          </template>
          <template v-for="(g, i) in groups" v-else :key="g.id">
            <template v-if="g.id === col">
              <div class="col-head">
                <span class="num">{{ i + 1 }}</span>
                <button class="icon" :disabled="i === 0 || busy" title="Commit earlier" @click="shift(i, -1)">
                  <ChevronLeftIcon :size="14" />
                </button>
                <button class="icon" :disabled="i === groups.length - 1 || busy" title="Commit later" @click="shift(i, 1)">
                  <ChevronRightIcon :size="14" />
                </button>
                <span class="spacer" />
                <button
                  v-if="!g.auto"
                  class="mini"
                  title="Replace the message with a suggestion for this column's changes"
                  @click="resetMessage(g)"
                >
                  Suggest
                </button>
                <button v-if="!g.cards.length" class="mini" title="Remove this column" @click="removeGroup(g.id)">Remove</button>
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
            </template>
          </template>

          <article v-for="card in sorted(cardsOf(col))" :key="card.key" class="card" :class="{ warn: warning(card, col) }">
            <div class="card-head" @pointerdown="dragCard($event, card)">
              <span class="symbol">{{ unitOf(card).symbol }}</span>
              <span v-if="KIND_LABEL[unitOf(card).kind]" class="kind">{{ KIND_LABEL[unitOf(card).kind] }}</span>
              <span v-if="isPartial(card)" class="kind" title="Other lines of this block are in another column">part</span>
              <span class="spacer" />
              <span class="count"
                ><span class="add">+{{ counts(card).added }}</span> <span class="del">-{{ counts(card).removed }}</span></span
              >
            </div>
            <div class="file" :title="unitOf(card).path">
              <span class="muted">{{ folder(unitOf(card).path) }}</span>{{ fileName(unitOf(card).path)
              }}<span v-if="unitOf(card).label !== unitOf(card).symbol" class="muted"> · {{ unitOf(card).label }}</span>
            </div>
            <div v-if="reasonFor(card, col)" class="reason">{{ reasonFor(card, col) }}</div>
            <div v-if="warning(card, col)" class="warn-text">{{ warning(card, col) }}</div>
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
                <option v-for="o in groups.filter((x) => x.id !== col)" :key="o.id" :value="o.id">
                  {{ colIndex(o.id) + 1 }}. {{ o.summary || "(no message)" }}
                </option>
                <option value="new">New commit</option>
                <option v-if="col !== OUT" :value="OUT">Leave uncommitted</option>
              </select>
              <button v-if="selected.get(card.key)?.size" class="mini" @click="clearSelection(card.key)">Clear selection</button>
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

        <button class="add-col" :disabled="busy" @click="addGroup">Add commit</button>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">
          <template v-if="warnings">{{ warnings }} {{ warnings === 1 ? "block uses" : "blocks use" }} something committed later. </template>
          {{ outCards.length ? `${outCards.length} left uncommitted. ` : "" }}{{
            splitting ? "Continue the reshape afterwards." : "Undo is available afterwards."
          }}
        </span>
        <button :disabled="busy" @click="emit('close')">Cancel</button>
        <button
          class="primary"
          :disabled="busy || loading || !filled.length || missingMessage"
          :title="missingMessage ? 'Every commit needs a summary.' : 'Stage and commit each column in turn (git commit)'"
          @click="commitAll"
        >
          {{ busy ? "Committing..." : `Commit all (${filled.length} ${filled.length === 1 ? "commit" : "commits"})` }}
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

.small {
  font-size: 0.75rem;
}
</style>
