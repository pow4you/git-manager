<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { RefLabel, Row, Segment } from "../api";
import { relativeTime, WORK_TREE } from "../api";
import { startDrag, type DropDetail } from "../drag";

const props = defineProps<{
  rows: Row[];
  maxCols: number;
  truncated: boolean;
  selected: string | null;
  /** Text of the uncommitted changes row, e.g. "Uncommitted changes (3 files, +40 -12)". */
  workTreeLabel?: string;
  /** Commits of the checked-out branch that can be reordered by dragging (newest first). */
  reorderable?: string[];
}>();
const emit = defineEmits<{
  select: [hash: string];
  rowMenu: [row: Row, x: number, y: number];
  refMenu: [label: RefLabel, x: number, y: number];
  /** A branch or commit was dropped onto a branch label. */
  refDrop: [detail: DropDetail, branch: string];
  /** A commit was dropped onto another commit of the branch. */
  reorder: [dragged: string, onto: string];
}>();

const canReorder = computed(() => new Set((props.reorderable?.length ?? 0) > 1 ? props.reorderable : []));

function dragRow(e: PointerEvent, row: Row) {
  if (row.hash === WORK_TREE) return;
  const tags = canReorder.value.has(row.hash) ? ["commit", "chain"] : ["commit"];
  startDrag(e, { tags, id: row.hash, label: `${row.hash.slice(0, 7)} ${row.subject}` });
}

function dragRef(e: PointerEvent, r: RefLabel) {
  if (r.kind === "tag") return;
  e.stopPropagation();
  startDrag(e, { tags: ["branch"], id: r.name, label: r.name });
}

const isLocal = (r: RefLabel) => r.kind === "local" || r.kind === "head";

function onRowMenu(row: Row, e: MouseEvent) {
  emit("select", row.hash);
  emit("rowMenu", row, e.clientX, e.clientY);
}

// Row height and lane geometry follow the root font size like the rem values in the CSS
// (--row-height is 1.625rem). Scrolling and the SVG work in pixels, so they are measured here.
const REM = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
const ROW = 1.625 * REM;
const LANE = 0.875 * REM;
const PAD = 0.5 * REM;
const LANE_COLORS = 8;
const OVERSCAN = 10;

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewHeight = ref(600);

// Very wide graphs are cut off rather than squeezing the subject column.
const graphWidth = computed(() => Math.min(Math.max(props.maxCols, 1), 16) * LANE + PAD);

const range = computed(() => {
  const start = Math.max(0, Math.floor(scrollTop.value / ROW) - OVERSCAN);
  const end = Math.min(props.rows.length, Math.ceil((scrollTop.value + viewHeight.value) / ROW) + OVERSCAN);
  return { start, end };
});
const visible = computed(() =>
  props.rows.slice(range.value.start, range.value.end).map((row, i) => ({ row, index: range.value.start + i })),
);

const x = (col: number) => PAD / 2 + col * LANE + LANE / 2;
const color = (col: number) => `var(--lane-${col % LANE_COLORS})`;

function segmentPath([a, b]: Segment, y0: number, y1: number): string {
  if (a === b) return `M${x(a)} ${y0}V${y1}`;
  const mid = (y0 + y1) / 2;
  return `M${x(a)} ${y0}C${x(a)} ${mid} ${x(b)} ${mid} ${x(b)} ${y1}`;
}

function onScroll() {
  if (scroller.value) scrollTop.value = scroller.value.scrollTop;
}

let observer: ResizeObserver | null = null;
onMounted(() => {
  if (!scroller.value) return;
  observer = new ResizeObserver(() => {
    viewHeight.value = scroller.value?.clientHeight ?? 600;
  });
  observer.observe(scroller.value);
});
onBeforeUnmount(() => observer?.disconnect());

function scrollToIndex(index: number) {
  const el = scroller.value;
  if (!el || index < 0) return;
  const top = index * ROW;
  if (top < el.scrollTop) el.scrollTop = top;
  else if (top + ROW > el.scrollTop + el.clientHeight) el.scrollTop = top - el.clientHeight + ROW * 3;
}

function scrollToHash(hash: string) {
  scrollToIndex(props.rows.findIndex((r) => r.hash === hash));
}

function onKey(e: KeyboardEvent) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  e.preventDefault();
  const current = props.rows.findIndex((r) => r.hash === props.selected);
  const next = Math.min(props.rows.length - 1, Math.max(0, current + (e.key === "ArrowDown" ? 1 : -1)));
  const row = props.rows[next];
  if (row) {
    emit("select", row.hash);
    scrollToIndex(next);
  }
}

function scrollToTop() {
  if (scroller.value) scroller.value.scrollTop = 0;
  scrollTop.value = 0;
}

defineExpose({ scrollToHash, scrollToTop });
</script>

<template>
  <div ref="scroller" class="graph" tabindex="0" @scroll="onScroll" @keydown="onKey">
    <div v-if="rows.length === 0" class="empty muted">No commits yet.</div>
    <div class="spacer" :style="{ height: rows.length * ROW + (truncated ? ROW : 0) + 'px' }">
      <div
        v-for="{ row, index } in visible"
        :key="row.hash"
        class="row"
        :class="{ selected: row.hash === selected, worktree: row.hash === WORK_TREE }"
        :style="{ transform: `translateY(${index * ROW}px)` }"
        :data-accept="canReorder.has(row.hash) ? 'chain' : undefined"
        :data-drop-id="row.hash"
        data-hint-commit="Reorder here in Reshape..."
        @click="emit('select', row.hash)"
        @contextmenu.prevent="onRowMenu(row, $event)"
        @pointerdown="dragRow($event, row)"
        @gm-drop="emit('reorder', ($event as CustomEvent<DropDetail>).detail.payload.id, row.hash)"
      >
        <svg class="lanes" :width="graphWidth" :height="ROW">
          <path
            v-for="(s, i) in row.top"
            :key="'t' + i"
            :d="segmentPath(s, 0, ROW / 2)"
            :stroke="color(s[0])"
          />
          <path
            v-for="(s, i) in row.bottom"
            :key="'b' + i"
            :d="segmentPath(s, ROW / 2, ROW)"
            :stroke="color(s[1])"
            :stroke-dasharray="row.hash === WORK_TREE ? '3 3' : undefined"
          />
          <circle
            v-if="row.hash === WORK_TREE"
            :cx="x(row.col)"
            :cy="ROW / 2"
            r="4.5"
            fill="var(--bg)"
            :stroke="color(row.col)"
            stroke-width="1.5"
            stroke-dasharray="2.4 1.6"
          />
          <circle
            v-else
            :cx="x(row.col)"
            :cy="ROW / 2"
            :r="row.parents.length > 1 ? 3 : 4"
            :fill="row.parents.length > 1 ? 'var(--bg)' : color(row.col)"
            :stroke="color(row.col)"
            stroke-width="2"
          />
        </svg>
        <div class="subject">
          <span
            v-for="r in row.refs"
            :key="r.kind + r.name"
            class="badge"
            :class="r.kind"
            :title="r.kind === 'tag' ? r.name : `${r.name} (right-click for branch actions, drag onto a branch to merge)`"
            :data-accept="isLocal(r) ? 'branch commit' : undefined"
            :data-drop-id="r.name"
            :data-hint-branch="`Merge into ${r.name}...`"
            :data-hint-commit="`Move or copy to ${r.name}...`"
            @contextmenu.prevent.stop="r.kind !== 'tag' && emit('refMenu', r, $event.clientX, $event.clientY)"
            @pointerdown="dragRef($event, r)"
            @gm-drop.stop="emit('refDrop', ($event as CustomEvent<DropDetail>).detail, r.name)"
            ><span class="name">{{ r.name }}</span></span
          >
          <span class="text">{{ row.hash === WORK_TREE ? workTreeLabel || row.subject : row.subject }}</span>
        </div>
        <div class="author muted">{{ row.author }}</div>
        <div class="date muted">{{ row.hash === WORK_TREE ? "" : relativeTime(row.time) }}</div>
      </div>
      <div
        v-if="truncated"
        class="row more muted"
        :style="{ transform: `translateY(${rows.length * ROW}px)` }"
      >
        Older history not shown ({{ rows.length }} most recent commits).
      </div>
    </div>
  </div>
</template>

<style scoped>
.graph {
  position: relative;
  overflow: auto;
  height: 100%;
  outline: none;
}

.spacer {
  position: relative;
}

.row {
  position: absolute;
  left: 0;
  right: 0;
  height: var(--row-height);
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding-right: 0.75rem;
  cursor: default;
}

.row:hover {
  background: var(--bg-hover);
}

.row.selected {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.row.more {
  padding-left: 1rem;
  font-style: italic;
}

.lanes {
  flex: none;
}

.lanes path {
  fill: none;
  stroke-width: 2;
}

.subject {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 0.25rem;
  overflow: hidden;
}

/* Ref badges give way to the subject when space is short. */
.subject .badge {
  flex: 0 1 auto;
  min-width: 1.5rem;
  max-width: 10rem;
  overflow: hidden;
}

/* The badge is a flex box; the name inside it is what gets the ellipsis. */
.subject .badge .name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.subject .text {
  flex: 1 0 7.5rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.author {
  flex: none;
  width: 8.125rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.date {
  flex: none;
  width: 6.25rem;
  text-align: right;
  white-space: nowrap;
}

.empty {
  padding: 1.5rem;
}

.row.worktree .text {
  font-style: italic;
  color: var(--text-muted);
}

.row.worktree.selected .text {
  color: var(--text);
}
</style>
