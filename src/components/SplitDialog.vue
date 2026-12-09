<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-vue-next";
import type { SplitUnit } from "../api";
import { api, errorText } from "../api";
import { useEscapeLayer } from "../layers";
import { startDrag, type DropDetail } from "../drag";

// `splitting`: a commit of a reshape is being redone in parts; there is no Undo then, the
// reshape's Abort covers it.
const props = defineProps<{ repo: string; splitting: boolean }>();
const emit = defineEmits<{ close: []; done: [message: string] }>();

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

const OUT = -1;
type Target = number | "new";
const units = ref<SplitUnit[]>([]);
const groups = ref<Group[]>([]);
const outCards = ref<Card[]>([]);
const loading = ref(true);
const busy = ref(false);
const error = ref<string | null>(null);
const open = ref<Set<string>>(new Set());
const expanded = ref<Set<number>>(new Set());
const selected = ref<Map<number, Set<string>>>(new Map());
let anchor: { card: number; line: string } | null = null;
const proposedIn = new Map<string, number>();
useEscapeLayer(() => !busy.value && emit("close"));
let nextId = 1;
let nextKey = 1;
const COLLAPSED_LINES = 12;
const byId = computed(() => new Map(units.value.map((u, i) => [u.id, { ...u, index: i }])));
const unitOf = (c: Card) => byId.value.get(c.unit)!;

function fullCard(u: SplitUnit): Card {
  return { key: nextKey++, unit: u.id, lines: u.whole ? [] : u.lines.map((l) => l.id) };
}
onMounted(async () => {
  try {
    const p = await api.splitPropose(props.repo);
    units.value = p.units;
    groups.value = p.groups.map((g) => ({ id: nextId++, ...g, auto: true }));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});


function unitsOf(ids: string[]) {
  return ids
    .map((id) => byId.value.get(id))
    .filter((u): u is SplitUnit & { index: number } => !!u)
    .sort((a, b) => a.index - b.index);
function cardsOf(col: number): Card[] {
  return col === OUT ? outCards.value : (groups.value.find((g) => g.id === col)?.cards ?? []);
}

const leftOut = computed(() => {
  const used = new Set(groups.value.flatMap((g) => g.units));
  return units.value.filter((u) => !used.has(u.id));
});

/** Group index of each unit; -1 when left out. */
function sorted(cards: Card[]): Card[] {
  return [...cards].sort((a, b) => (byId.value.get(a.unit)?.index ?? 0) - (byId.value.get(b.unit)?.index ?? 0));
}

/** Which unit defines each name. */
function colIndex(col: number): number {
  return groups.value.findIndex((g) => g.id === col);
}

/** Why a unit would not work where it is: it uses a name that comes later or not at all. */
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

function moveTo(id: string, target: number | "out" | "new") {
  for (const g of groups.value) g.units = g.units.filter((u) => u !== id);
  if (target === "out") return;
function move(key: number, target: Target, lines?: string[]) {
  const from = locate(key);
  if (!from) return;
  const u = unitOf(from.card);
  let col: number;
  if (target === "new") {
    groups.value.push({ id: nextId++, summary: "", description: "", units: [id], auto: true });
    return;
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
  groups.value.find((g) => g.id === target)?.units.push(id);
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

function dragUnit(e: PointerEvent, u: SplitUnit) {
  if (!busy.value) startDrag(e, { tags: ["split-unit"], id: u.id, label: `${fileName(u.path)}: ${u.label}` });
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
const firstPlace = computed(() => {
  const m = new Map<string, number>();
  groups.value.forEach((g, i) => g.cards.forEach((c) => !m.has(c.unit) && m.set(c.unit, i)));
  return m;
});
const definer = computed(() => {
  const m = new Map<string, string>();
  for (const u of units.value) for (const d of u.defines) m.set(d, u.id);
  return m;
});
function warning(card: Card, col: number): string | null {
  if (col === OUT) return null;
  const at = colIndex(col);
  for (const name of unitOf(card).uses) {
    const d = definer.value.get(name);
    if (!d || d === card.unit) continue;
    const there = firstPlace.value.get(d);
    if (there === undefined) return `Uses ${name}, which is left uncommitted.`;
    if (there > at) return `Uses ${name}, which is added in a later commit.`;
  }
  return null;
}
const warnings = computed(() => groups.value.reduce((n, g) => n + g.cards.filter((c) => warning(c, g.id)).length, 0));
function reasonFor(card: Card, col: number): string {
  const u = unitOf(card);
  return proposedIn.get(u.id) === col && !isPartial(card) ? u.reason : "";
}
function idsOf(g: Group): string[] {
  return sorted(g.cards).flatMap((c) => (unitOf(c).whole || !isPartial(c) ? [c.unit] : c.lines));
}
// Messages that were not edited follow the changes in their group.
let timer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => JSON.stringify(groups.value.map((g) => [g.id, g.units, g.auto])),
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
    if (!l) for (const g of groups.value) suggestedFor.set(g.id, JSON.stringify(g.units));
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
          Covers every uncommitted change, staged or not. Each column becomes one commit, from left to right; drag
          changes between columns. Your files are not touched.
        </p>
      </header>

      <div v-if="loading" class="body muted">Reading the changes...</div>
      <div v-else-if="units.length" class="board">
        <section
          class="column out"
          data-accept="split-unit"
          data-hint-split-unit="Leave uncommitted"
          @gm-drop="onDrop($event, 'out')"
        >
          <h3>Left uncommitted</h3>
          <p v-if="!leftOut.length" class="muted hint">Drop changes here to keep them out of every commit.</p>
          <template v-for="u in leftOut" :key="u.id">
            <article class="card" @pointerdown="dragUnit($event, u)">
              <div class="card-line">
                <span class="file" :title="u.path"><span class="muted">{{ folder(u.path) }}</span>{{ fileName(u.path) }}</span>
                <span class="count"><span class="add">+{{ u.added }}</span> <span class="del">-{{ u.removed }}</span></span>
              </div>
              <div class="label">{{ u.label }}</div>
              <div class="card-tools">
                <select class="move" :value="''" @change="onMove(u.id, $event)">
                  <option value="" disabled>Move to...</option>
                  <option v-for="(g, i) in groups" :key="g.id" :value="g.id">{{ i + 1 }}. {{ g.summary || "(no message)" }}</option>
                  <option value="new">New commit</option>
                </select>
                <button v-if="u.lines.length" class="mini" @click="toggle(u.id)">{{ open.has(u.id) ? "Hide" : "Lines" }}</button>
              </div>
              <div v-if="open.has(u.id)" class="lines">
                <div v-for="(l, k) in u.lines" :key="k" :class="l.kind === '+' ? 'l-add' : l.kind === '-' ? 'l-del' : ''">{{ l.kind }}{{ l.text }}</div>
                <div v-if="u.moreLines" class="muted">{{ u.moreLines }} more lines</div>
              </div>
            </article>
          </template>
        </section>

        <section
          v-for="(g, i) in groups"
          :key="g.id"
          class="column"
          data-accept="split-unit"
          :data-hint-split-unit="`Move to commit ${i + 1}`"
          @gm-drop="onDrop($event, g.id)"
        >
          <div class="col-head">
            <span class="num">{{ i + 1 }}</span>
            <button class="icon" :disabled="i === 0 || busy" title="Commit earlier" @click="shift(i, -1)">
              <ChevronLeftIcon :size="14" />
            </button>
            <button class="icon" :disabled="i === groups.length - 1 || busy" title="Commit later" @click="shift(i, 1)">
              <ChevronRightIcon :size="14" />
            </button>
            <span class="spacer" />
            <button v-if="!g.auto" class="mini" title="Replace the message with a suggestion for this column's changes" @click="resetMessage(g)">
              Suggest
            </button>
            <button v-if="!g.units.length" class="mini" title="Remove this column" @click="removeGroup(g.id)">Remove</button>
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
          <p v-if="!g.units.length" class="muted hint">Empty; it is skipped.</p>
          <article
            v-for="u in unitsOf(g.units)"
            :key="u.id"
            class="card"
            :class="{ warn: warning(u) }"
            @pointerdown="dragUnit($event, u)"
          >
            <div class="card-line">
              <span class="file" :title="u.path"><span class="muted">{{ folder(u.path) }}</span>{{ fileName(u.path) }}</span>
              <span class="count"><span class="add">+{{ u.added }}</span> <span class="del">-{{ u.removed }}</span></span>
            </div>
            <div class="label">{{ u.label }}</div>
            <div v-if="warning(u)" class="warn-text">{{ warning(u) }}</div>
            <div class="card-tools">
              <select class="move" :value="''" @change="onMove(u.id, $event)">
                <option value="" disabled>Move to...</option>
                <option v-for="o in groups.filter((x) => x.id !== g.id)" :key="o.id" :value="o.id">
                  {{ groups.indexOf(o) + 1 }}. {{ o.summary || "(no message)" }}
                </option>
                <option value="new">New commit</option>
                <option value="out">Leave uncommitted</option>
              </select>
              <button v-if="u.lines.length" class="mini" @click="toggle(u.id)">{{ open.has(u.id) ? "Hide" : "Lines" }}</button>
            </div>
            <div v-if="open.has(u.id)" class="lines">
                <div v-for="(l, k) in u.lines" :key="k" :class="l.kind === '+' ? 'l-add' : l.kind === '-' ? 'l-del' : ''">{{ l.kind }}{{ l.text }}</div>
                <div v-if="u.moreLines" class="muted">{{ u.moreLines }} more lines</div>
              </div>
          </article>
        </section>

        <button class="add-col" :disabled="busy" @click="addGroup">Add commit</button>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">
          <template v-if="warnings">{{ warnings }} {{ warnings === 1 ? "change uses" : "changes use" }} something committed later. </template>
          {{ leftOut.length ? `${leftOut.length} left uncommitted. ` : "" }}{{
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
  width: min(1200px, 96vw);
  height: min(720px, 92vh);
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 16px 20px 8px;
}

h2 {
  margin: 0 0 4px;
  font-size: 16px;
}

header p {
  margin: 0;
}

.body {
  padding: 12px 20px;
}

.board {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 10px;
  align-items: stretch;
  overflow-x: auto;
  padding: 8px 20px 12px;
}

.column {
  flex: 0 0 280px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

.column.out {
  flex-basis: 240px;
  border-style: dashed;
}

h3 {
  margin: 2px 2px 4px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}

.col-head {
  display: flex;
  align-items: center;
  gap: 2px;
}

.num {
  min-width: 18px;
  font-weight: 600;
  color: var(--text-muted);
}

.icon {
  display: inline-grid;
  place-items: center;
  padding: 2px;
}

.spacer {
  flex: 1;
}

.summary,
textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 4px 6px;
  resize: vertical;
  user-select: text;
}

.summary {
  font-weight: 600;
}

textarea {
  font-size: 12px;
}

select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1px 4px;
}

.mini {
  padding: 0 6px;
  font-size: 11px;
}

.hint {
  margin: 2px;
  font-size: 12px;
}

.card {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 6px 8px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  cursor: grab;
}

.card.warn {
  border-color: var(--warn);
}

.card-line {
  display: flex;
  gap: 6px;
  min-width: 0;
.symbol {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--mono);
  font-weight: 600;
  font-size: 12px;
}
.kind {
  flex: none;
  padding: 0 5px;
  font-size: 10px;
  line-height: 15px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  color: var(--text-muted);
}

.file {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  direction: rtl;
  text-align: left;
}

.count {
  font-size: 11px;
  font-family: var(--mono);
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}

.reason {
  font-size: 12px;
  color: var(--text-muted);
}

.warn-text {
  font-size: 12px;
  color: var(--warn);
}

.card-tools {
  display: flex;
  gap: 6px;
  align-items: center;
}

.move {
  font-size: 11px;
}

.lines {
  margin: 2px 0 0;
  max-height: 220px;
  overflow: auto;
  font-family: var(--mono);
  font-size: 11px;
  line-height: 1.45;
  background: var(--bg-subtle);
  border-radius: var(--radius);
  padding: 4px 0;
  user-select: text;
  cursor: text;
}

.lines > div {
  display: block;
  padding: 0 6px;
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
  width: 30px;
  padding-right: 4px;
  text-align: right;
  color: var(--text-muted);
  user-select: none;
}
.text {
  padding: 0 6px 0 2px;
}

.l-add {
  background: var(--diff-add);
}

.l-del {
  background: var(--diff-del);
}

.line.sel {
  outline: 1px solid var(--accent);
  outline-offset: -1px;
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
  padding: 0 20px 8px;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}

.small {
  font-size: 12px;
}
</style>
