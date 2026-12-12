<script setup lang="ts">
// Box: one commit of the graph: lanes, branch labels, subject, author and date. Click selects it,
// right-click opens its menu; it can be dragged onto a branch, or onto another commit of the
// branch to reorder. While a graph search shows, rows that do not match are dimmed.
import { computed } from "vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/api";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { openRowMenu } from "@/menus";
import { useGraphSearchStore } from "@/stores/graphSearch";
import { useHistoryStore } from "@/stores/history";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import GraphLanes from "./GraphLanes.vue";
import RefBadge from "./RefBadge.vue";
import RowAuthor from "./RowAuthor.vue";
import RowDate from "./RowDate.vue";
import RowText from "./RowText.vue";

const props = defineProps<{ row: Row }>();
const history = useHistoryStore();
const search = useGraphSearchStore();
const operations = useOperationsStore();
const repo = useRepoStore();

const isWorkTree = computed(() => props.row.hash === WORK_TREE);
/** Commits of the checked-out branch can be dragged onto each other to reorder (two or more). */
const reorderable = computed(() => repo.ownCommits.length > 1 && repo.ownCommits.includes(props.row.hash));

function select() {
  void history.select(props.row.hash);
}

function menu(e: MouseEvent) {
  select();
  openRowMenu(props.row, e.clientX, e.clientY);
}

function drag(e: PointerEvent) {
  if (isWorkTree.value) return;
  const tags = reorderable.value ? ["commit", "chain"] : ["commit"];
  startDrag(e, { tags, id: props.row.hash, label: `${props.row.hash.slice(0, 7)} ${props.row.subject}` });
}
</script>

<template>
  <div
    class="row"
    :class="{
      selected: row.hash === history.selected,
      worktree: isWorkTree,
      unmatched: search.active && !search.isMatch(row.hash),
      match: search.active && search.isMatch(row.hash),
    }"
    :data-accept="reorderable ? 'chain' : undefined"
    :data-drop-id="row.hash"
    :data-hint-commit="t('history.graph.reorderHint')"
    @click="select"
    @contextmenu.prevent="menu"
    @pointerdown="drag"
    @gm-drop="operations.reorder(($event as CustomEvent<DropDetail>).detail.payload.id, row.hash)"
  >
    <GraphLanes :row="row" />
    <div class="subject">
      <RefBadge v-for="r in row.refs" :key="r.kind + r.name" class="ref" :label="r" />
      <RowText class="text" :row="row" />
    </div>
    <RowAuthor :author="row.author" />
    <RowDate v-if="!isWorkTree" :time="row.time" />
    <span v-else class="date-space" />
  </div>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding-right: 0.75rem;
  cursor: default;
}

.row:hover {
  background: var(--bg-hover);
}

.row.unmatched > * {
  opacity: 0.35;
}

.row.match .text {
  font-weight: 600;
}

.row.selected {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.subject {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 0.25rem;
  overflow: hidden;
}

/* Branch labels give way to the subject when space is short. */
.ref {
  flex: 0 1 auto;
  min-width: 1.5rem;
  max-width: 10rem;
  overflow: hidden;
}

.text {
  flex: 1 0 7.5rem;
}

.worktree .text {
  font-style: italic;
  color: var(--text-muted);
}

.worktree.selected .text {
  color: var(--text);
}

.date-space {
  flex: none;
  width: 6.25rem;
}
</style>
